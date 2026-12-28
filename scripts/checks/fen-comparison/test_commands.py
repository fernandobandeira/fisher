"""Exercise generated-command reuse without building the three readers."""

from contextlib import redirect_stderr, redirect_stdout
import hashlib
import io
import os
from pathlib import Path
import random
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import commands
import generate as generator
import run


LINES = (
    ("position\x00", "position\u2028fen", "", "position\x0bstartpos"),
    ("position\ufeff", "position\u0085fen", "é", "position\x1fstartpos"),
)
RAW = tuple("".join(f"{line}\n" for line in lines).encode("utf-8") for lines in LINES)
# These byte fixtures exercise every production source path while keeping the
# test identities independent of the checkout's sources and staged identities.
SOURCE_FIXTURES = {
    "scripts/checks/fen-comparison/generate.py": b"# Test generator\n",
    "verification/expectations/perft/perft.epd": b"# Test perft positions\n",
    "verification/expectations/fen-verdicts/verdicts.tsv": b"# Test FEN verdicts\n",
    "strength/tools/clock-match-build-requirements.txt": b"# Test build requirements\n",
    "strength/tools/clock-match-requirements.txt": b"# Test requirements\n",
}
CACHE_SCRIPT_FIXTURES = {
    "scripts/checks/fen-comparison/commands.py": b"# Test seed and batch loop\n",
    "scripts/checks/fen-comparison/run.py": b"# Test command stream writer\n",
}


class CommandsTest(unittest.TestCase):
    def setUp(self):
        self.scratch = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.root = self.scratch / "checkout"
        self.root.mkdir()
        self.cache = self.scratch / "commands"
        self.cache.mkdir()
        self.identities = self.root / commands.IDENTITIES
        self.identities.parent.mkdir(parents=True)
        rows = [
            f"commands\t{seed}\t4\t2\t{len(data)}\t{hashlib.sha256(data).hexdigest()}"
            for seed, data in zip((1, 2), RAW, strict=True)
        ]
        for relative, data in (SOURCE_FIXTURES | CACHE_SCRIPT_FIXTURES).items():
            target = self.root / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        for relative, data in SOURCE_FIXTURES.items():
            rows.append(f"source\t{relative}\t{len(data)}\t{hashlib.sha256(data).hexdigest()}")
        self.identities.write_text("\n".join(rows) + "\n", encoding="utf-8")
        self.enterContext(patch.multiple(commands, ROOT=self.root, COMMANDS_PER_SEED=4, BATCH_SIZE=2))
        self.batches = [(1, LINES[0][:2]), (1, LINES[0][2:]), (2, LINES[1][:2]), (2, LINES[1][2:])]

    def compare(self, *, fresh=False, generated=None, cache=None):
        accepted = ("no rejection", "ignored", "ignored")
        received = []

        def readers(_, lines):
            received.append(tuple(lines))
            return iter([accepted] * len(lines))

        def batches(seed):
            if generated is not None:
                yield from generated(seed)
            else:
                yield from (list(lines) for batch_seed, lines in self.batches if batch_seed == seed)

        stdout, stderr = io.StringIO(), io.StringIO()
        with (patch.object(commands, "fresh_batches", side_effect=batches) as generate,
              patch.object(run, "compare_readers", side_effect=readers),
              redirect_stdout(stdout), redirect_stderr(stderr)):
            result = run.compare({}, self.cache if cache is None else cache, fresh)
        self.assertTrue(result)
        return generate, received, stdout.getvalue(), stderr.getvalue()

    def entry(self):
        return self.cache / f"{commands.identify().key}.utf8"

    def assert_all_batches(self, received):
        self.assertEqual(received, [lines for _, lines in self.batches])

    def seed_cache(self):
        self.compare()
        self.assertEqual(self.entry().read_bytes(), b"".join(RAW))

    def test_missing_then_hit_preserves_order_and_lf_only(self):
        generate, received, original, notice = self.compare()
        self.assertEqual([call.args for call in generate.call_args_list], [(1,), (2,)])
        self.assertIn("generating fresh", notice)
        self.assert_all_batches(received)
        self.assertEqual(self.entry().read_bytes(), b"".join(RAW))
        generate, received, hit, notice = self.compare()
        generate.assert_not_called()
        self.assert_all_batches(received)
        self.assertEqual(hit, original)
        for raw in RAW:
            self.assertIn(hashlib.sha256(raw).hexdigest(), hit)
        self.assertIn("cache hit", notice)

    def test_explicit_fresh_regenerates_even_with_a_hit(self):
        self.seed_cache()
        generate, received, _, notice = self.compare(fresh=True)
        self.assertEqual(generate.call_count, 2)
        self.assert_all_batches(received)
        self.assertIn("generating fresh", notice)

    def test_changed_committed_source_disables_cache_and_save(self):
        for path in SOURCE_FIXTURES:
            with self.subTest(path=path):
                self.seed_cache()
                before = self.entry()
                source = self.root / path
                original = source.read_bytes()
                source.write_bytes(bytes([original[0] ^ 1]) + original[1:])
                try:
                    generate, received, _, notice = self.compare()
                    self.assertEqual(generate.call_count, 2)
                    self.assert_all_batches(received)
                    self.assertIn(path, notice)
                    self.assertEqual(list(self.cache.iterdir()), [before])
                finally:
                    source.write_bytes(original)

    def test_changed_runtime_uses_new_address(self):
        self.seed_cache()
        old = self.entry()
        for module in (commands.chess, commands.random):
            with self.subTest(module=module.__name__):
                source = self.scratch / f"{module.__name__}.py"
                source.write_bytes(Path(module.__file__).read_bytes() + b"\n# changed source\n")
                with patch.object(module, "__file__", str(source)):
                    self.assertNotEqual(self.entry(), old)
                    generate, received, _, notice = self.compare()
                    self.assertEqual(generate.call_count, 2)
                    self.assert_all_batches(received)
                    self.assertIn("generating fresh", notice)
        other_version = "3.12.16" if commands.sys.version.startswith("3.12.15") else "3.12.15"
        with patch.object(commands.sys, "version", other_version):
            self.assertNotEqual(self.entry(), old)
            generate, received, _, _ = self.compare()
            self.assertEqual(generate.call_count, 2)
            self.assert_all_batches(received)

    def test_changed_cache_script_uses_new_address(self):
        self.seed_cache()
        old_entry = self.entry()
        for relative, data in CACHE_SCRIPT_FIXTURES.items():
            source = self.root / relative
            with self.subTest(path=relative):
                source.write_bytes(data + b"\n")
                try:
                    self.assertNotEqual(self.entry(), old_entry)
                    generate, received, _, notice = self.compare()
                    self.assertEqual(generate.call_count, 2)
                    self.assert_all_batches(received)
                    self.assertIn("generating fresh", notice)
                    self.assertEqual(old_entry.read_bytes(), b"".join(RAW))
                    self.assertEqual(self.entry().read_bytes(), b"".join(RAW))
                finally:
                    source.write_bytes(data)

    def test_fresh_batches_keep_seed_and_rng_between_batches(self):
        with patch.object(generator, "EXPECTATIONS", self.root / "verification/expectations"):
            for seed in (1, 2):
                with self.subTest(seed=seed):
                    rng = random.Random(seed)
                    expected = [[line for line, _ in generator.generate(rng, 2)] for _ in range(2)]
                    self.assertEqual(list(commands.fresh_batches(seed)), expected)

    def test_unusable_runtime_metadata_disables_cache_and_save(self):
        self.seed_cache()
        entry = self.entry()
        for module, field, invalid_values in (
            (commands.chess, "__version__", (None, "", 1)),
            (commands.chess, "__file__", (None, "", "relative.py", [])),
            (commands.random, "__file__", (None,)),
            (commands._random, "__spec__", (None, SimpleNamespace(), SimpleNamespace(origin=None))),
        ):
            for invalid in invalid_values:
                with (self.subTest(module=module.__name__, field=field, value=invalid),
                      patch.object(module, field, invalid)):
                    self.assert_runtime_cache_unavailable(entry)
            with (self.subTest(module=module.__name__, field=field, missing=True),
                  patch.dict(vars(module))):
                delattr(module, field)
                self.assert_runtime_cache_unavailable(entry)

    def assert_runtime_cache_unavailable(self, entry):
        generate, received, _, notice = self.compare()
        self.assertEqual(generate.call_count, 2)
        self.assert_all_batches(received)
        self.assertIn("cache unavailable", notice)
        self.assertEqual(list(self.cache.iterdir()), [entry])
        self.assertEqual(entry.read_bytes(), b"".join(RAW))

    def test_no_cache_does_not_identify_inputs(self):
        batches = [[list(lines) for batch_seed, lines in self.batches if batch_seed == seed]
                   for seed in (1, 2)]
        accepted = ("no rejection", "ignored", "ignored")
        with (patch.object(commands, "current_identity") as identify,
              patch.object(commands, "fresh_batches", side_effect=batches) as generate,
              patch.object(run, "compare_readers", side_effect=lambda _, lines: iter([accepted] * len(lines))) as read,
              redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO())):
            self.assertTrue(run.compare({}, None, False))
        identify.assert_not_called()
        self.assertEqual([call.args for call in generate.call_args_list], [(1,), (2,)])
        self.assert_all_batches([tuple(call.args[1]) for call in read.call_args_list])

    def test_damaged_stale_and_nonregular_entries_generate_fresh(self):
        entry = self.entry()
        clean = b"".join(RAW)
        for damage in (b"", clean + b"x", b"x" + clean[1:], RAW[1] + RAW[0]):
            with self.subTest(size=len(damage)):
                entry.write_bytes(damage)
                generate, received, _, notice = self.compare()
                self.assertEqual(generate.call_count, 2)
                self.assert_all_batches(received)
                self.assertIn("generating fresh", notice)
                self.assertEqual(entry.read_bytes(), damage)
        entry.unlink()
        os.mkfifo(entry)
        generate, received, _, notice = self.compare()
        self.assertEqual(generate.call_count, 2)
        self.assert_all_batches(received)
        self.assertIn("generating fresh", notice)

    def test_unavailable_paths_and_symlinks_generate_fresh(self):
        self.seed_cache()
        target = self.scratch / "outside"
        target.write_bytes(self.entry().read_bytes())
        self.entry().unlink()
        self.entry().symlink_to(target)
        generate, received, _, notice = self.compare()
        self.assertEqual(generate.call_count, 2)
        self.assert_all_batches(received)
        self.assertIn("generating fresh", notice)
        self.assertTrue(self.entry().is_symlink())
        self.assertEqual(target.read_bytes(), b"".join(RAW))
        aliases = self.scratch / "alias"
        aliases.symlink_to(self.cache, target_is_directory=True)
        for unavailable in (self.scratch / "missing", target, aliases, self.root):
            with self.subTest(cache=unavailable):
                generate, received, _, notice = self.compare(cache=unavailable)
                self.assertEqual(generate.call_count, 2)
                self.assert_all_batches(received)
                self.assertIn("generating fresh", notice)
        self.assertTrue(self.entry().is_symlink())

    def test_invalid_or_missing_identities_disables_cache(self):
        self.seed_cache()
        baseline = self.identities.read_bytes()
        first, second, sources = baseline.split(b"\n", 2)
        for bad, reason in (
            (second + b"\n" + first + b"\n" + sources, "unexpected seed order"),
            (baseline.replace(b"commands\t1\t4\t2\t", b"commands\t1\t4\t1\t"), "invalid command count"),
            (baseline.replace(b"commands\t1\t4\t2\t", b"commands\t1\t3\t2\t"), "invalid command count"),
            (b"", "unexpected seed order"),
            (b"\xff", "utf-8"),
            (None, "identities.tsv"),
        ):
            with self.subTest(identities=None if bad is None else bad[:20]):
                if bad is None:
                    self.identities.unlink()
                else:
                    self.identities.write_bytes(bad)
                generate, received, _, notice = self.compare()
                self.assertEqual(generate.call_count, 2)
                self.assert_all_batches(received)
                self.assertIn(reason, notice)
                self.assertEqual(len(list(self.cache.iterdir())), 1)

    def test_fresh_digest_drift_is_diagnostic_and_never_saved(self):
        def changed(seed):
            for batch_seed, lines in self.batches:
                if batch_seed == seed:
                    yield ["X" + lines[0][1:], lines[1]]

        generate, received, stdout, notice = self.compare(generated=changed)
        self.assertEqual(generate.call_count, 2)
        self.assertEqual(len(received), 4)
        self.assertIn("Xosition", received[0][0])
        self.assertEqual(stdout.count("4 commands agree"), 2)
        self.assertIn("Seed 1", notice)
        self.assertIn("Seed 2", notice)
        self.assertFalse(list(self.cache.iterdir()))

    def test_changed_input_during_generation_prevents_save(self):
        source = self.root / commands.SOURCES[0]

        def changed(seed):
            yield from (list(lines) for batch_seed, lines in self.batches if batch_seed == seed)
            if seed == 2:
                with source.open("ab") as file:
                    file.write(b"\n")

        generate, received, _, notice = self.compare(generated=changed)
        self.assertEqual(generate.call_count, 2)
        self.assert_all_batches(received)
        self.assertIn("could not be saved", notice)
        self.assertFalse(list(self.cache.iterdir()))

    def test_source_changed_while_reading_cache_forces_fresh_generation(self):
        self.seed_cache()
        entry = self.entry()
        source = self.root / commands.SOURCES[1]
        read_file = commands.read_file

        def change_source(path, limit, directory=None):
            data = read_file(path, limit, directory)
            if path == entry.name:
                with source.open("ab") as file:
                    file.write(b"\n")
            return data

        with patch.object(commands, "read_file", side_effect=change_source):
            generate, received, _, notice = self.compare()
        self.assertEqual(generate.call_count, 2)
        self.assert_all_batches(received)
        self.assertIn("generating fresh", notice)
        self.assertEqual(entry.read_bytes(), b"".join(RAW))

    def test_both_disagreements_replay_and_minimize_on_fresh_and_hit(self):
        self.seed_cache()
        rejection = ("no rejection", 'reject "expected startpos or fen"', "reject")
        outputs = []
        for fresh in (True, False):
            with self.subTest(fresh=fresh):
                batches = [list(lines) for _, lines in self.batches]
                stdout = io.StringIO()
                with (patch.object(commands, "fresh_batches", side_effect=(batches[:2], batches[2:])) as generate,
                      patch.object(run, "compare_readers", side_effect=lambda _, lines: iter([rejection] * len(lines))) as read,
                      patch.object(run, "minimize", return_value="position") as minimize,
                      redirect_stdout(stdout), redirect_stderr(io.StringIO())):
                    self.assertFalse(run.compare({}, self.cache, fresh))
                self.assertEqual(generate.call_count, 2 if fresh else 0)
                self.assertEqual(minimize.call_count, 2)
                self.assertEqual([call.args[1] for call in read.call_args_list],
                                 [batches[0], [LINES[0][0]], ["position"],
                                  batches[2], [LINES[1][0]], ["position"]])
                self.assertIn("Seed 1, command 1 disagrees", stdout.getvalue())
                self.assertIn("Seed 2, command 1 disagrees", stdout.getvalue())
                outputs.append(stdout.getvalue())
        self.assertEqual(*outputs)

    def test_generator_and_reader_errors_escape_cache_handling(self):
        def broken(_):
            raise RuntimeError("generator broke")

        with self.assertRaisesRegex(RuntimeError, "generator broke"):
            self.compare(generated=broken)
        self.assertFalse(list(self.cache.iterdir()))
        self.seed_cache()
        with (patch.object(run, "compare_readers", side_effect=RuntimeError("reader broke")),
              redirect_stderr(io.StringIO()), self.assertRaisesRegex(RuntimeError, "reader broke")):
            run.compare({}, self.cache, False)


if __name__ == "__main__":
    unittest.main()
