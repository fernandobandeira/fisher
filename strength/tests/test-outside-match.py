#!/usr/bin/env python3
"""Offline checks for the independently specified cases in fisher-4b2."""

from importlib.util import find_spec
from io import StringIO
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

# Use the hash-pinned fixture environment locally and the supplied venv in Actions.
if find_spec("chess") is None:
    setup = runpy.run_path(str(Path(__file__).with_name("run-clock-match-fixtures")))
    with TemporaryDirectory(prefix="fisher-outside-match-fixtures-") as snapshot:
        python = setup["fixture_python"](Path(snapshot))
    os.execv(python, [python, "-I", __file__, *sys.argv[1:]])

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import outside_match as match
sys.path.pop(0)


BASE = "a" * 40
MEASURED = "b" * 40
STOCKFISH = "stockfish-19"
ROOT = Path(__file__).resolve().parents[2]
SERIES = runpy.run_path(str(ROOT / "strength/tests/test-series.py"))
FIXTURES = ROOT / "strength/tests/clocked-sprt-fixtures"
FORFEIT_FEN = "rnbqkb1r/pp1pppp1/5n2/2p4p/2P1P2P/8/PP1P1PP1/RNBQKBNR w KQkq - 0 4"
OPENINGS = [SERIES["OPENINGS"][round_number][0] for round_number in (1, 2)]
EXPECTATIONS = ROOT / "verification/expectations/outside-match"


def staged_rows(filename):
    for line in (EXPECTATIONS / filename).read_text(encoding="utf-8").splitlines():
        if not line.startswith("#"):
            yield [field.replace(r"\n", "\n") for field in line.split("\t")]


def normal_games(revision):
    for round_number, moves in enumerate((SERIES["DRAW"], SERIES["MATE"]), 1):
        for fisher_white in (True, False):
            pgn = SERIES["game"](round_number, moves, fisher_white, "10+0.1")
            yield (
                pgn.replace(f"measured-{SERIES['MEASURED']}", f"fisher-{revision}")
                .replace(f"opponent-{SERIES['OPPONENT']}", STOCKFISH)
                .replace('[Event "Fastchess Tournament"]',
                         f'[Event "Fastchess Tournament"]\n[Round "{round_number}"]')
            )


def forfeit_games(filename, revision, fisher_wins, round_number=1):
    winner = f"fisher-{revision}" if fisher_wins else STOCKFISH
    loser = STOCKFISH if fisher_wins else f"fisher-{revision}"
    return (FIXTURES / filename).read_text(encoding="utf-8").replace(
        "measured-" + "a" * 40, winner,
    ).replace("opponent-" + "b" * 40, loser).replace('[Round "1"]', f'[Round "{round_number}"]')


class OutsideMatchTest(unittest.TestCase):
    def check_forfeit_pair(self, record, expected, error):
        if expected == "reject":
            with self.assertRaisesRegex(ValueError, error):
                match.read_games(StringIO(record), [FORFEIT_FEN], 1, BASE)
        else:
            self.assertEqual(expected, "accept")
            stats = match.score(match.read_games(StringIO(record), [FORFEIT_FEN], 1, BASE))
            self.assertEqual((stats["wins"], stats["points"]), (2, 2))

    def test_staged_pgn_replay(self):
        for case, (fixture, find, replacement, expected) in enumerate(staged_rows("outside-match.tsv"), 1):
            with self.subTest(case=case, fixture=fixture):
                original = forfeit_games(fixture, BASE, True)
                self.assertEqual(original.count(find), 1)
                self.check_forfeit_pair(original.replace(find, replacement, 1), expected,
                                        "illegal move|termination disagrees")

    def check_staged_validation(self, filename, errors):
        _, _, _, transcript, _, _ = next(staged_rows("outside-match-validation.tsv"))
        for case, (fixture, count, find, replacement, expected, reason) in enumerate(
                staged_rows(filename), 1):
            with self.subTest(case=case, reason=reason):
                if fixture == "stockfish-19-uci":
                    if count == "0":
                        text = replacement
                    else:
                        self.assertEqual(transcript.count(find), int(count))
                        text = transcript.replace(find, replacement)
                    if expected == "reject":
                        with self.assertRaisesRegex(ValueError, errors[case]):
                            match.stockfish_identity(text)
                    else:
                        self.assertEqual(expected, "accept")
                        self.assertEqual(match.stockfish_identity(text), "Stockfish 19")
                else:
                    original = (FIXTURES / fixture).read_text(encoding="utf-8")
                    self.assertEqual(original.count(find), int(count))
                    record = (original.replace(find, replacement)
                              .replace("measured-", "fisher-")
                              .replace(f"opponent-{MEASURED}", STOCKFISH))
                    self.check_forfeit_pair(record, expected, errors.get(case, "termination disagrees"))

    def test_staged_validation(self):
        self.check_staged_validation("outside-match-validation.tsv", {
            2: "rejected the UCI settings", 3: "support for UCI_Elo=1800", 4: "uciok and readyok",
            5: "unexpected engines", 6: "unexpected engines", 7: "opening FEN or setup",
            8: "time control", 9: "time control", 10: "continued play", 13: "continued play",
        })

    def test_staged_endings(self):
        self.check_staged_validation("outside-match-endings.tsv", {
            1: "illegal move in PGN: e1g1q", 2: "illegal move in PGN: e1h1",
            6: "reports a legal move as an illegal move: e1g1",
            7: "ending reason disagrees", 9: "ending reason disagrees",
            12: "multiple ending reasons", 13: "multiple ending reasons", 14: "continued play",
        })

    def test_staged_limits(self):
        self.check_staged_validation("outside-match-limits.tsv", {5: "support for UCI_Elo=1800"})

    def test_staged_draws(self):
        for case, (fen, move, reason, expected) in enumerate(staged_rows("outside-match-draws.tsv"), 1):
            with self.subTest(case=case, reason=reason):
                record = (
                    f'[FEN "{fen}"]\n[Result "1/2-1/2"]\n[PlyCount "1"]\n[Termination "normal"]\n\n'
                    f'{move} {{{reason}}} 1/2-1/2\n'
                )
                tags = match.read_record(record)
                if expected == "reject":
                    with self.assertRaisesRegex(ValueError, "ending reason disagrees"):
                        match.replay_result(record, tags)
                else:
                    self.assertEqual(expected, "accept")
                    self.assertEqual(match.replay_result(record, tags), (1, "normal"))

    def test_schedule(self):
        schedule = match.schedule(200, BASE, MEASURED)
        self.assertEqual(schedule, [
            (1, 20, (BASE, MEASURED)), (21, 20, (MEASURED, BASE)),
            (41, 20, (BASE, MEASURED)), (61, 20, (MEASURED, BASE)),
            (81, 20, (BASE, MEASURED)), (101, 20, (MEASURED, BASE)),
            (121, 20, (BASE, MEASURED)), (141, 20, (MEASURED, BASE)),
            (161, 20, (BASE, MEASURED)), (181, 20, (MEASURED, BASE)),
        ])

    def test_play_command_uses_the_same_conditions_for_each_build(self):
        with TemporaryDirectory() as temporary, patch.object(match.subprocess, "run") as run:
            root = Path(temporary)
            for commit in (BASE, MEASURED):
                directory = root / commit
                match.play_block("fastchess", "stockfish", commit, commit, "openings.epd", 21, 20, directory)
                command = json.loads((directory / "fastchess-command.json").read_text())
                self.assertEqual(command, [
                    "fastchess", "-engine", f"cmd={commit}", f"name=fisher-{commit}",
                    "-engine", "cmd=stockfish", "name=stockfish-19", "option.Threads=1", "option.Hash=16",
                    "option.UCI_LimitStrength=true", "option.UCI_Elo=1800",
                    "-each", "proto=uci", "tc=10+0.1", "timemargin=0",
                    "-openings", "file=openings.epd", "format=epd", "order=sequential", "start=21",
                    "-rounds", "20", "-games", "2", "-concurrency", "2",
                    "-pgnout", "file=games.pgn", "notation=uci", "append=false",
                    "-recover", "-autosaveinterval", "0", "-ratinginterval", "0",
                ])
                self.assertEqual(run.call_args.args[0], command)
                self.assertEqual(run.call_args.kwargs["cwd"], directory)

    def test_complete_pairs_ignore_finish_order(self):
        records = list(normal_games(BASE))
        games = match.read_games(StringIO("".join(records)), OPENINGS, 21, BASE)
        reversed_games = match.read_games(StringIO("".join(reversed(records))), OPENINGS, 21, BASE)
        self.assertEqual(games, reversed_games)
        self.assertEqual(set(games), {(21, True), (21, False), (22, True), (22, False)})
        stats = match.score(games)
        self.assertEqual((stats["wins"], stats["draws"], stats["losses"]), (1, 2, 1))
        self.assertEqual((stats["games"], stats["pairs"], stats["points"]), (4, 2, 2))
        self.assertEqual(stats["abnormal_endings"], {})

    def test_rejects_incomplete_or_incorrect_games(self):
        first, *rest = normal_games(BASE)
        cases = (
            (first, "Missing game"),
            (first + first + "".join(rest[1:]), "duplicate game"),
            (first.replace(STOCKFISH, "unknown") + "".join(rest), "unexpected engines"),
            (first.replace('[Round "1"]', '[Round "2"]') + "".join(rest), "opening FEN"),
            (first.replace(OPENINGS[0], FORFEIT_FEN) + "".join(rest), "opening FEN"),
            (first.replace("10+0.1", "10+1") + "".join(rest), "time control"),
            (first.replace("a1a2", "a1a8", 1) + "".join(rest), "illegal move"),
            (first.replace("a1a2 ", "", 1) + "".join(rest), "invalid UCI movetext"),
            (first.rsplit("1/2-1/2", 1)[0] + "\n\n" + "".join(rest), "inconsistent result"),
            (first.replace("1/2-1/2", "*") + "".join(rest), "inconsistent result"),
            (first.replace("1/2-1/2", "1-0") + "".join(rest), "final position"),
            (first.replace('"normal"', '"adjudication"') + "".join(rest), "invalid termination"),
            (first.replace('"normal"', '"time forfeit"') + "".join(rest), "invalid termination"),
        )
        for pgn, message in cases:
            with self.subTest(message=message):
                with self.assertRaisesRegex(ValueError, message):
                    match.read_games(StringIO(pgn), OPENINGS, 21, BASE)

    def test_forfeits_and_paired_standard_error(self):
        opening_fens = [*OPENINGS, FORFEIT_FEN]
        games = [match.read_games(StringIO("".join(normal_games(revision)) + forfeit_games(
            "loss-on-time.pgn", revision, wins, 3,
        )), opening_fens, 1, revision) for revision, wins in ((BASE, False), (MEASURED, True))]
        base, measured = map(match.score, games)
        self.assertEqual((base["wins"], base["draws"], base["losses"], base["points"]), (1, 2, 3, 2))
        self.assertEqual(
            (measured["wins"], measured["draws"], measured["losses"], measured["points"]), (3, 2, 1, 4),
        )
        self.assertEqual(base["abnormal_endings"], {"fisher": {"loss on time": 2}})
        self.assertEqual(measured["abnormal_endings"], {"Stockfish": {"loss on time": 2}})
        self.assertAlmostEqual(base["score"], 1/3)
        self.assertAlmostEqual(measured["score"], 2/3)
        self.assertAlmostEqual(base["standard_error"], 1/6)
        self.assertAlmostEqual(measured["standard_error"], 1/6)
        comparison = match.compare(*games)
        self.assertAlmostEqual(comparison["score_ratio"], 2)
        self.assertAlmostEqual(comparison["difference_percentage_points"], 100/3)
        self.assertAlmostEqual(comparison["standard_error_percentage_points"], 100/3)
        self.assertIsNone(match.compare(*[{k: v for k, v in game.items() if k[0] == 3}
                                           for game in games])["score_ratio"])

    def test_crash_and_illegal_moves_awarded_by_fastchess(self):
        for fixture, cause in (("crash.pgn", "crash or stall"), ("illegal-first.pgn", "illegal move"),
                               ("illegal-later.pgn", "illegal move")):
            with self.subTest(fixture=fixture):
                pgn = forfeit_games(fixture, MEASURED, True)
                stats = match.score(match.read_games(StringIO(pgn), [FORFEIT_FEN], 1, MEASURED))
                self.assertEqual((stats["wins"], stats["points"]), (2, 2))
                self.assertEqual(stats["abnormal_endings"], {"Stockfish": {cause: 2}})

        pgn = forfeit_games("illegal-later.pgn", MEASURED, True)
        for broken in (pgn.replace("a7a6 ", "", 1), pgn.replace("} 0-1", "}", 1)):
            with self.assertRaisesRegex(ValueError, "invalid UCI movetext|inconsistent result"):
                match.read_games(StringIO(broken), [FORFEIT_FEN], 1, MEASURED)

        wrong_winner = pgn.replace('"0-1"', '"1-0"', 1).replace("} 0-1", "} 1-0", 1)
        with self.assertRaisesRegex(ValueError, "termination disagrees with result"):
            match.read_games(StringIO(wrong_winner), [FORFEIT_FEN], 1, MEASURED)

    def test_incomplete_block_keeps_evidence_and_stops(self):
        def play(fastchess, stockfish, engine, commit, openings, first, count, out):
            out.mkdir(parents=True)
            (out / "games.pgn").write_text(next(normal_games(commit)), encoding="utf-8")
            (out / "fastchess.log").write_text("partial match log\n", encoding="utf-8")

        with TemporaryDirectory() as temporary, patch.object(match, "play_block", side_effect=play) as run:
            out = Path(temporary)
            with self.assertRaisesRegex(ValueError, "Missing game"):
                match.run_matches("fastchess", "stockfish", {BASE: BASE, MEASURED: MEASURED},
                                  "openings.epd", OPENINGS, [(1, 2, (BASE, MEASURED))], out, {"matches": []})
            run.assert_called_once()
            block = out / "openings-001-002" / BASE
            self.assertTrue((block / "games.pgn").is_file())
            self.assertTrue((block / "fastchess.log").is_file())
            self.assertFalse((out / "summary.md").exists())
            attempts = json.loads((out / "manifest.json").read_text())["matches"]
            self.assertEqual([attempt["status"] for attempt in attempts], ["failed"])

    def test_opening_file_pin(self):
        openings = ROOT / "strength/positions/openings.epd"
        self.assertEqual(len(match.read_openings(openings)), 200)
        with TemporaryDirectory() as temporary:
            changed = Path(temporary) / "changed.epd"
            changed.write_bytes(openings.read_bytes() + b"\n")
            with self.assertRaisesRegex(ValueError, "opening file SHA-256"):
                match.read_openings(changed)

    def test_download_failure_and_checksum_prevent_extraction(self):
        def download_bad_bytes(command, **kwargs):
            self.assertEqual(command[0], "curl")
            Path(command[command.index("-o") + 1]).write_bytes(b"altered archive")

        with TemporaryDirectory() as temporary:
            with patch.object(match.subprocess, "run", side_effect=download_bad_bytes) as run:
                with self.assertRaisesRegex(ValueError, "Stockfish archive SHA-256"):
                    match.install_stockfish(Path(temporary))
                run.assert_called_once()
        with TemporaryDirectory() as temporary:
            with patch.object(match.subprocess, "run", side_effect=subprocess.CalledProcessError(22, "curl")) as run:
                with self.assertRaises(subprocess.CalledProcessError):
                    match.install_stockfish(Path(temporary))
                run.assert_called_once()

    def test_stockfish_identity_options_and_readiness(self):
        uci = """\
id name Stockfish 19
option name Threads type spin default 1 min 1 max 1024
option name Hash type spin default 16 min 1 max 33554432
option name UCI_LimitStrength type check default false
option name UCI_Elo type spin default 1320 min 1320 max 3190
uciok
readyok
"""
        self.assertEqual(match.stockfish_identity(uci), "Stockfish 19")
        for changed in (uci.replace("19", "18", 1), uci.replace("UCI_Elo", "Other"),
                        uci.replace("uciok\n", ""), uci.replace("readyok\n", "")):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                match.stockfish_identity(changed)

    def test_distinct_revisions_and_runner_version(self):
        with self.assertRaisesRegex(ValueError, "different commits"):
            match.resolve_revisions("HEAD", "HEAD^{commit}")
        with self.assertRaises(subprocess.CalledProcessError):
            match.resolve_revisions("HEAD", "no-such-outside-match-revision")
        with self.assertRaisesRegex(ValueError, "fastchess version"):
            match.check_fastchess_version("fastchess alpha 1.8.3 compiled for ubuntu-latest wrong-build (CI)")


if __name__ == "__main__":
    unittest.main()
