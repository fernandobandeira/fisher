"""Integration seams for the pinned strength tools."""

from contextlib import redirect_stdout
from hashlib import sha256
from io import StringIO
import json
import os
from pathlib import Path
import shlex
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

import strength_match as match


class Integration(unittest.TestCase):
    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.out = Path(temporary.name).resolve()
        self.candidate = "a" * 40

    def test_archive_and_compiler_by_seat(self):
        def archive(commit, source, *paths):
            if paths == ("blood",):
                (source / "blood/fisher").mkdir(parents=True)
                (source / "blood/workspace.blood").touch()
                (source / "blood/fisher/package.blood").touch()
                (source / "blood/package.lock").write_text("Lock { deps: [] }\n")
            self.assertEqual(commit, self.candidate if paths == ("blood",) else match.CONTROL)

        def build(command, *, cwd, **options):
            if command[0] == "blood":
                self.assertEqual(command[3:], ["--frozen", "build", "fisher.main", "--release",
                                               "-o", cwd.parent / "fisher"])
                self.assertEqual(cwd.name, "blood")
                self.assertFalse(Path(command[2]).exists())
                (cwd.parent / "fisher").write_bytes(b"Blood build")
                (cwd.parent / "fisher").chmod(0o755)
            else:
                self.assertEqual(command[:7], ["cargo", "+1.99.1", "build", "--locked",
                                               "--release", "-p", "fisher"])
                target = Path(command[-1])
                self.assertFalse(target.exists())
                (target / "release").mkdir(parents=True)
                (target / "release/fisher").write_bytes(b"Rust build")
                (target / "release/fisher").chmod(0o755)

        with patch.object(match, "archive", side_effect=archive) as export, \
                patch.object(match.subprocess, "run", side_effect=build), \
                patch.object(match.subprocess, "check_output", side_effect=[
                    "blood 0.0.25 (store vintage #e480e909)\n", "rustc 1.99.1\n",
                ]):
            for commit, name, contents in (
                (self.candidate, "measured", b"Blood build"),
                (match.CONTROL, "opponent", b"Rust build"),
            ):
                engine = self.out / name
                match.build_engine(commit, engine)
                self.assertEqual(engine.read_bytes(), contents)
                identity = json.loads(engine.with_suffix(".json").read_text())
                self.assertEqual(identity["commit"], commit)
                self.assertEqual(identity["sha256"], sha256(contents).hexdigest())
        self.assertEqual([call.args[2:] for call in export.call_args_list],
                         [("blood",), ("verification",), ()])

    def test_builds_drop_overrides_before_running_tools(self):
        overrides = {"RUSTFLAGS": "-Copt-level=0", "CARGO_PROFILE_RELEASE_OPT_LEVEL": "0",
                     "CARGO_ENCODED_RUSTFLAGS": "--cfg=private", "BLOOD_CPU": "generic"}

        def archive(commit, source, *paths):
            if paths == ("blood",):
                (source / "blood/fisher").mkdir(parents=True)
                for path in ("workspace.blood", "fisher/package.blood", "package.lock"):
                    (source / "blood" / path).touch()

        def check_environment(command, **options):
            self.assertTrue(overrides.keys().isdisjoint(options.get("env", os.environ)))
            self.assertEqual(options["env"]["BLOOD_TOOLCHAIN_AUTO"], "0")
            self.assertEqual(options["env"]["BLOOD_OFFLINE"], "1")
            return "blood 0.0.25" if command[0] == "blood" else "rustc 1.99.1"

        def build(command, **options):
            check_environment(command, **options)
            output = command[-1]
            if command[0] == "cargo":
                output = output / "release/fisher"
                output.parent.mkdir(parents=True)
            output.touch(mode=0o755)

        with patch.dict(os.environ, overrides, clear=True), patch.object(match, "archive", side_effect=archive), \
                patch.object(match.subprocess, "check_output", side_effect=check_environment), \
                patch.object(match.subprocess, "run", side_effect=build):
            for commit, seat in ((self.candidate, "measured"), (match.CONTROL, "opponent")):
                with self.subTest(seat=seat):
                    match.build_engine(commit, self.out / seat)
                    raw = (self.out / f"{seat}.json").read_text()
                    identity = json.loads(raw)
                    self.assertEqual(identity["ignored_environment_names"], sorted(overrides))
                    self.assertEqual(identity["build_settings"]["profile"], "release")
                    self.assertNotIn("-Copt-level=0", raw)
                    self.assertNotIn("--cfg=private", raw)
                    self.assertNotIn('"generic"', raw)

    def test_external_cargo_config_is_refused_before_either_build(self):
        cargo = self.out / "cargo-home"
        cargo.mkdir()
        (cargo / "config.toml").write_text('[profile.release]\nopt-level = 0\n')
        with patch.dict(os.environ, {"CARGO_HOME": str(cargo)}), \
                patch.object(match, "build_blood") as blood, patch.object(match, "build_rust") as rust:
            for commit, seat in ((self.candidate, "measured"), (match.CONTROL, "opponent")):
                with self.assertRaisesRegex(ValueError, "external Cargo config"):
                    match.build_engine(commit, self.out / seat)
        blood.assert_not_called()
        rust.assert_not_called()

    def test_clock_join_checks_both_seats_before_calling_judge(self):
        artifacts = self.out / "artifacts"
        result = self.out / "joined"
        openings = self.out / "openings.epd"
        openings.write_text("pinned opening\n")
        tool = SimpleNamespace(OPENINGS=openings, chess=SimpleNamespace(__version__="1.11.2"),
                               match_parts=lambda: [SimpleNamespace(number=1), SimpleNamespace(number=2)])

        def write_part(number, seat, commit, language, binary, recorded=None):
            part = artifacts / f"clock-match-{number}"
            part.mkdir(parents=True, exist_ok=True)
            (part / seat).write_bytes(binary)
            (part / f"{seat}.json").write_text(json.dumps({
                "commit": commit, "language": language, "sha256": sha256(recorded or binary).hexdigest(),
            }))

        for number in (1, 2):
            write_part(number, "measured", self.candidate, "Blood", b"Blood build")
            write_part(number, "opponent", match.CONTROL, "Rust", b"Rust build")

        with patch.object(sys, "argv", ["check-clock-match", "--join", str(artifacts), str(result)]), \
                patch.object(match, "load_script", return_value=tool), \
                patch.object(tool, "join_matches", create=True, return_value=1) as judge:
            for seat, commit, language, binary, recorded in (
                ("measured", "b" * 40, "Blood", b"Blood build", None),
                ("measured", self.candidate, "Blood", b"changed Blood build", None),
                ("measured", self.candidate, "Blood", b"changed Blood build", b"Blood build"),
                ("opponent", match.CONTROL, "Rust", b"changed Rust build", None),
                ("opponent", "b" * 40, "Rust", b"Rust build", None),
            ):
                with self.subTest(seat=seat, commit=commit, binary=binary, recorded=recorded):
                    write_part(2, seat, commit, language, binary, recorded)
                    with self.assertRaisesRegex(ValueError, "commit|SHA-256"):
                        match.run_clock()
                    judge.assert_not_called()
                    self.assertFalse(result.exists())
                    write_part(2, "measured", self.candidate, "Blood", b"Blood build")
                    write_part(2, "opponent", match.CONTROL, "Rust", b"Rust build")
            self.assertEqual(match.run_clock(), 1)
            judge.assert_called_once_with(artifacts, result, ["pinned opening"], "success")
            joined = json.loads((result / "engines.json").read_text())
            self.assertEqual(joined["measured"]["commit"], self.candidate)
            self.assertEqual(joined["opponent"]["sha256"], sha256(b"Rust build").hexdigest())

    def test_sprt_roles_are_checked_before_openings_for_play_and_replay(self):
        with match.pinned_tools() as root:
            tool = match.load_script(root / "strength/tools/clocked-sprt", "pinned_sprt_cli")
            for measured, opponent in ((match.CONTROL, self.candidate),
                                       (self.candidate, "b" * 40), (match.CONTROL, match.CONTROL)):
                for replay in ([], ["--pgn", "kept.pgn"]):
                    with self.subTest(measured=measured, opponent=opponent, replay=replay):
                        arguments = [str(tool.__file__), measured, opponent, "no-loss", "1", "1",
                                     str(self.out / "evidence"), *replay]
                        with patch.object(sys, "argv", arguments), \
                                patch.object(match, "revision", side_effect=lambda ref: ref), \
                                patch.object(tool, "fetch_openings") as draw, \
                                patch.object(tool, "play") as play:
                            with self.assertRaisesRegex(tool.Refused, "control|candidate"):
                                match.configure_sprt(tool)
                                tool.main(tool.RunState())
                        draw.assert_not_called()
                        play.assert_not_called()

    def test_clock_launch_matches_pin_except_for_executables(self):
        with match.pinned_tools() as root:
            tool = match.load_script(root / "strength/tools/check-clock-match", "pinned_clock_match")
            pin = self.out / "pin"
            candidate = self.out / "candidate"
            pin.mkdir()
            candidate.mkdir()
            runner = self.out / "fastchess"
            part = tool.match_parts()[1]
            openings = tool.OPENINGS.read_text().splitlines()
            with patch.object(tool, "runner_cores", return_value=2), \
                    patch.object(tool, "run_match", return_value=(0, False, 1)), \
                    patch.object(match.platform, "platform", return_value="fixture"), \
                    patch.object(match.subprocess, "run"), \
                    patch.object(match.subprocess, "check_output", return_value="fixture\n"), \
                    redirect_stdout(StringIO()):
                tool.play_match(runner, pin, part, openings)
                with patch.object(match, "build_engine") as build:
                    match.play_clock(tool, runner, candidate, part, openings, self.candidate)
            self.assertEqual([(self.candidate, candidate / "measured"),
                              (match.CONTROL, candidate / "opponent")],
                             [call.args for call in build.call_args_list])
            expected = shlex.split((pin / "command.sh").read_text())
            expected[2] = "cmd=./measured"
            expected[5] = "cmd=./opponent"
            expected[expected.index("-openings") + 1] = "file=openings.epd"
            self.assertEqual(shlex.split((candidate / "command.sh").read_text()), expected)
            self.assertEqual((candidate / "openings.epd").read_bytes(), tool.OPENINGS.read_bytes())


if __name__ == "__main__":
    unittest.main()
