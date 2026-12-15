"""Exercise the hosted SPRT command against offline Git and Actions history."""

import csv
from io import StringIO
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest

from clocked_sprt import ROOT


HEADER = (ROOT / "strength/sprt-records.tsv").read_text().splitlines()[0] + "\n"
DECLARATIONS = "id\tdecision\tmeasured\topponent\ttest\tview\treads\texpected\n"
REPOSITORY = "owner/fisher"
WORKFLOW = ".github/workflows/clocked-sprt.yml"
URL = f"https://github.com/{REPOSITORY}/actions/runs"

GH = r'''#!/usr/bin/env python3
import json
import os
from pathlib import Path
import sys

root = Path(os.environ["FIXTURES"])
assert os.environ.get("GH_TOKEN") == "fixture-token"
args = sys.argv[1:]
if args[0] == "api":
    endpoint = args[-1].split("?")[0]
    if endpoint.endswith("/artifacts"):
        file = root / (endpoint.split("/")[-2] + "-artifacts.json")
    elif "/attempts/" in endpoint and endpoint.endswith("/jobs"):
        _, run, _, attempt, _ = endpoint.rsplit("/", 4)
        file = root / (run + "-" + attempt + "-jobs.json")
    elif "/attempts/" in endpoint:
        _, run, _, attempt = endpoint.rsplit("/", 3)
        file = root / (run + "-" + attempt + ".json")
    elif "/workflows/" in endpoint:
        file = root / "runs.json"
    else:
        file = root / (endpoint.split("/")[-1] + ".json")
    print(file.read_text())
elif args[:2] == ["run", "download"]:
    run = args[2]
    destination = Path(args[args.index("--dir") + 1])
    names = [args[i + 1] for i, value in enumerate(args) if value == "--name"]
    for name in names:
        path = destination if len(names) == 1 else destination / name
        path.mkdir(parents=True, exist_ok=True)
        for source in (root / run / name).iterdir():
            (path / source.name).write_bytes(source.read_bytes())
else:
    raise ValueError(args)
'''

JUDGE = '''#!/usr/bin/env python3
import os

assert "GH_TOKEN" not in os.environ
print("""Pairs counted: 1
Pair counts (0, 0.5, 1, 1.5, 2 points): [0, 0, 1, 0, 0]
Elo difference: 0
Log-likelihood ratio: 0
Games ending by loss on time among all games read: 0
Games ending by crash or stall among all games read: 0
Games ending by illegal move among all games read: 0
Result: no verdict yet""")
'''


class SprtHistory(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        local = subprocess.check_output(["git", "rev-parse", "--local-env-vars"], text=True)
        separate = {*local.splitlines(), "GITHUB_SHA"}
        cls.clean_environment = {key: value for key, value in os.environ.items() if key not in separate}

    def setUp(self):
        self.prepare_fixture()

    def prepare_fixture(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.repo = self.root / "dispatch"
        self.origin = self.root / "origin"
        self.fixtures = self.root / "fixtures"
        self.fixtures.mkdir()
        fake_gh = self.fixtures / "gh"
        fake_gh.write_text(GH)
        fake_gh.chmod(0o755)
        self.env = dict(self.clean_environment, GITHUB_RUN_ID="500", GITHUB_RUN_ATTEMPT="1",
                        GITHUB_SERVER_URL="https://github.com", GITHUB_REPOSITORY=REPOSITORY,
                        SPRT_DEFAULT_BRANCH="main", GH_TOKEN="fixture-token",
                        FIXTURES=str(self.fixtures),
                        PATH=f"{self.fixtures}{os.pathsep}{os.environ['PATH']}",
                        GIT_ALLOW_PROTOCOL="file", GIT_CONFIG_NOSYSTEM="1",
                        GIT_CONFIG_GLOBAL=os.devnull, GIT_TEMPLATE_DIR="",
                        GIT_AUTHOR_NAME="Fixture", GIT_AUTHOR_EMAIL="fixture@example.org",
                        GIT_COMMITTER_NAME="Fixture", GIT_COMMITTER_EMAIL="fixture@example.org")
        self.git(self.root, "clone", "-q", "--shared", "--no-checkout", str(ROOT), str(self.origin))
        self.git(self.origin, "switch", "-q", "--orphan", "sprt-fixture")
        (self.origin / "strength").mkdir()
        (self.origin / "expectations").mkdir()
        self.ledger = self.origin / "strength/sprt-records.tsv"
        self.ledger.write_text(HEADER)
        self.declarations = self.origin / "expectations/sprt-qualifications.tsv"
        self.declarations.write_text(DECLARATIONS)
        self.a = self.commit()
        self.git(self.origin, "branch", "-M", "main")
        self.git(self.origin, "commit", "-q", "--allow-empty", "-m", "opponent")
        self.b = self.git(self.origin, "rev-parse", "HEAD")
        self.git(self.root, "clone", "-q", "--shared", str(self.origin), str(self.repo))
        (self.repo / "scripts").mkdir()
        for name in ("hosted-sprt", "clocked_sprt.py", "sprt_statistic.py", "sprt_history.py"):
            source = ROOT / "scripts" / name
            if source.exists():
                shutil.copy2(source, self.repo / "scripts")
        judge = self.repo / "scripts/clocked-sprt"
        judge.write_text(JUDGE)
        judge.chmod(0o755)
        self.runs = []
        self.save_runs()

    def git(self, cwd, *args):
        env = {key: value for key, value in self.env.items() if key != "GH_TOKEN"}
        return subprocess.check_output(["git", *args], cwd=cwd, env=env, text=True).strip()

    def commit(self):
        self.git(self.origin, "add", ".")
        self.git(self.origin, "commit", "-q", "-m", "fixture")
        return self.git(self.origin, "rev-parse", "HEAD")

    def cli(self, *args):
        return subprocess.run([self.repo / "scripts/hosted-sprt", *args], cwd=self.repo,
                              env=self.env, text=True, capture_output=True)

    def plan(self, *, test="gain", view="measured", previous="", replay="", first=1, count=1,
             measured=None, opponent=None, syzygy=False, qualification=""):
        options = []
        if syzygy:
            options += ["--syzygy", "a" * 64]
        if qualification:
            options += ["--qualification", qualification]
        return self.cli("plan", *options, "--", measured or self.a, opponent or self.b, test,
                        str(first), str(count), previous, replay, str(view == "opponent").lower(),
                        str(self.root / "source" / "sprt-record"))

    def allowed(self, result):
        self.assertEqual(0, result.returncode, result.stderr)
        plan, matrix = result.stdout.splitlines()
        self.assertTrue(matrix.startswith("matrix="))
        return json.loads(plan.removeprefix("plan="))

    def refused(self, result, pattern):
        self.assertNotEqual(0, result.returncode, result.stdout)
        self.assertEqual("", result.stdout)
        self.assertRegex(result.stderr, pattern)

    def fixture_plan(self, run, **changes):
        return dict({"date": "2026-11-27", "run": str(run), "measured": self.a,
                     "opponent": self.b, "test": "gain", "first": 1, "count": 1,
                     "opponent_view": False, "replay": False, "source_run": "",
                     "prior_runs": [], "ranges": [{"first": 1, "count": 1}]}, **changes)

    def row(self, run, *, attempt=1, result="pass", detail="", **changes):
        fields = dict(date="2026-11-27", measured=self.a, opponent=self.b, test="gain",
                      view="measured", first=1, pairs_requested=1, prior_runs="", result=result,
                      run=f"{URL}/{run}" + (f"/attempts/{attempt}" if attempt > 1 else ""),
                      detail=detail)
        fields.update(changes)
        buffer = StringIO()
        writer = csv.DictWriter(buffer, HEADER.split(), delimiter="\t", lineterminator="\n")
        writer.writerow(fields)
        return buffer.getvalue()

    def publish(self, *rows):
        self.ledger.write_text(HEADER + "".join(rows))
        self.commit()

    def save_runs(self):
        self.save("runs.json", [{"total_count": len(self.runs), "workflow_runs": self.runs}])

    def save(self, file, value):
        (self.fixtures / file).write_text(json.dumps(value))

    def action(self, run, artifacts, *, attempt=1, **changes):
        entry = dict(id=run, run_attempt=attempt, status="completed", conclusion="success",
                     run_started_at=self.attempt_start(attempt), path=WORKFLOW,
                     head_branch="main", head_sha=self.b, event="workflow_dispatch",
                     repository={"full_name": REPOSITORY}, head_repository={"full_name": REPOSITORY})
        entry.update(changes)
        self.runs[:] = [other for other in self.runs if other["id"] != run] + [entry]
        self.save_runs()
        listed = []
        for artifact_id, (name, files) in enumerate(artifacts.items(), 1):
            listed.append(dict(id=artifact_id, name=name, expired=files is None))
            if files is not None:
                target = self.fixtures / str(run) / name
                target.mkdir(parents=True, exist_ok=True)
                for filename, content in files.items():
                    (target / filename).write_text(content)
        self.save(f"{run}-artifacts.json", [{"total_count": len(listed), "artifacts": listed}])
        self.save(f"{run}.json", entry)
        self.save(f"{run}-{attempt}.json", entry)

    @staticmethod
    def attempt_start(attempt):
        return f"2026-12-12T01:{attempt:02d}:00Z"

    def jobs(self, run, attempt, *jobs):
        self.save(f"{run}-{attempt}-jobs.json", [{"total_count": len(jobs), "jobs": [
            dict(id=attempt * 100 + index, run_attempt=attempt, name=name, conclusion=conclusion,
                 started_at=self.attempt_start(started).replace(":00Z", ":01Z"),
                 completed_at=self.attempt_start(started).replace(":00Z", ":45Z"),
                 steps=[dict(name=step, conclusion=result) for step, result in steps])
            for index, (name, conclusion, started, steps) in enumerate(jobs)
        ]}])

    def record_artifacts(self, run, *, attempt=1, result="pass", **changes):
        suffix = "" if attempt == 1 else f"-{attempt}"
        plan = self.fixture_plan(run, **changes)
        row = self.row(run, attempt=attempt, result=result, first=plan["first"],
                       pairs_requested=plan["count"], prior_runs=" ".join(plan["prior_runs"]))
        return {f"sprt-record{suffix}": {"record.tsv": row, "plan.json": json.dumps(plan),
                                        "games.pgn": "kept games"}}

    def test_P1_and_P9_fresh_or_void(self):
        self.allowed(self.plan())
        self.publish(self.row(101, result="void"))
        self.allowed(self.plan())

    def test_P2_P3_P5_P6_P7_P8_merged_verdict_blocks_independent_of_test(self):
        for run, outcome, row_options, plan_options in (
            (102, "pass", {}, {}),
            (103, "fail", {}, {}),
            (104, "inconclusive", {}, {}),
            (105, "pass", {"measured": self.b, "opponent": self.a}, {}),
            (106, "pass", {}, {"test": "no-loss"}),
            (107, "pass", {}, {"syzygy": True}),
        ):
            with self.subTest(run=run):
                self.publish(self.row(run, result=outcome, **row_options))
                self.refused(self.plan(**plan_options), f"run {run}")

    def test_P4_Actions_verdict_blocks_and_committed_copy_needs_no_download(self):
        self.action(110, self.record_artifacts(110))
        self.refused(self.plan(), "run 110")
        self.publish(self.row(110))
        (self.fixtures / "110-artifacts.json").unlink()
        self.refused(self.plan(), "run 110")

    def test_P10_P11_open_chain_blocks_even_after_expiry(self):
        self.publish(self.row(110, result="no verdict yet"))
        for files in ({"record.tsv": self.row(110, result="no verdict yet")}, None):
            with self.subTest(files=files):
                self.action(110, {"sprt-record": files})
                self.refused(self.plan(), r"run 110.*retained public record")
        self.publish(self.row(110, result="no verdict yet"),
                     self.row(111, first=2, prior_runs="110", result="no verdict yet"))
        self.refused(self.plan(), r"run 111.*retained public record")

    def test_P12_R1_R2_R3_unrecorded_run_and_same_view_recovery(self):
        artifacts = {"sprt-plan-1": {"plan.json": json.dumps(self.fixture_plan(110))},
                     "sprt-1-1": {"games.pgn": "kept games"}}
        self.action(110, artifacts)
        self.refused(self.plan(), r"run 110.*replay")
        self.refused(self.plan(replay="110", test="no-loss"), r"run 110.*qualification")
        self.refused(self.plan(replay="110", view="opponent"), r"run 110.*qualification")
        plan = self.allowed(self.plan(replay="110"))
        result = self.record(plan)
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertIn("replay of run 110", result.stdout)
        self.publish(result.stdout.splitlines()[-1] + "\n")
        self.env["GITHUB_RUN_ID"] = "502"
        self.refused(self.plan(replay="110"), r"run 110.*qualification")
        self.refused(self.plan(), "run 110")

    def test_P13_unrelated_actions_runs_are_ignored(self):
        for run, changes in ((101, {"head_branch": "other"}), (102, {"event": "push"}),
                             (103, {"path": ".github/workflows/other.yml"}),
                             (104, {"head_repository": {"full_name": "fork/fisher"}})):
            self.action(run, self.record_artifacts(run), **changes)
        self.allowed(self.plan())

    def test_C1_C2_C3_C4_continuation_checks_history(self):
        other = self.fixture_plan(111, first=2, source_run="110", prior_runs=["110"])
        self.action(110, self.record_artifacts(110, result="no verdict yet"))
        for row, blocker in (
            (self.row(111, result="void", first=2, prior_runs="110"), None),
            (self.row(111, result="no verdict yet", first=2, prior_runs="110"), "run 111"),
            (self.row(112, result="fail"), "run 112"),
        ):
            with self.subTest(blocker=blocker):
                self.publish(row)
                result = self.plan(first=2, previous="110")
                if blocker:
                    self.refused(result, blocker)
                else:
                    self.allowed(result)
        self.publish(self.row(110, result="no verdict yet"))
        self.action(111, {"sprt-plan-1": {"plan.json": json.dumps(other)}})
        self.refused(self.plan(first=2, previous="110"), r"run 111.*replay")

    def test_A1_A2_A3_A4_all_jobs_rerun(self):
        self.env["GITHUB_RUN_ATTEMPT"] = "2"
        self.action(500, {}, attempt=2, status="in_progress")
        for outcome in ("pass", "no verdict yet", "void", None):
            with self.subTest(outcome=outcome):
                if outcome:
                    self.publish(self.row(500, result=outcome))
                else:
                    self.publish(self.row(101, result="void"))
                    self.action(500, {"sprt-plan-1": {
                        "plan.json": json.dumps(self.fixture_plan(500)),
                    }}, attempt=2, status="in_progress")
                result = self.plan()
                if outcome == "void":
                    self.allowed(result)
                else:
                    self.refused(result, r"run 500.*attempt 1")

    def test_A3_void_rerun_keeps_original_dispatch(self):
        self.env["GITHUB_RUN_ATTEMPT"] = "2"
        self.action(500, {}, attempt=2, status="in_progress")
        self.publish(self.row(500, result="void"))
        self.refused(self.plan(test="no-loss"), r"run 500 attempt 2.*changed.*attempt 1")

    def record(self, plan):
        source = self.root / "source/sprt-record"
        shards = self.root / "shards"
        shards.mkdir(exist_ok=True)
        out = self.root / "record"
        if out.exists():
            shutil.rmtree(out)
        return self.cli("record", "--", json.dumps(plan), str(source), str(shards), str(out))

    def test_G1_G2_G3_G4_G5_partial_rerun_checks_before_play_and_record(self):
        plan = self.fixture_plan(500, source_run="110", source_attempt=1, first=2,
                                 prior_runs=["110"], attempt=1,
                                 ranges=[{"first": 2, "count": 1}])
        self.env["GITHUB_RUN_ATTEMPT"] = "2"
        self.action(500, {}, attempt=2, status="in_progress")
        source = self.root / "source/sprt-record"
        source.mkdir(parents=True)
        (source / "games.pgn").write_text("earlier")
        (source / "plan.json").write_text(json.dumps(self.fixture_plan(110)))
        original = self.row(110, result="no verdict yet")
        for outcome, competing in (("pass", False), (None, False), ("void", True), ("void", False)):
            with self.subTest(outcome=outcome, competing=competing):
                rows = [original]
                if outcome:
                    rows.append(self.row(500, result=outcome, first=2, prior_runs="110"))
                if competing:
                    rows.append(self.row(501, result="no verdict yet", first=2, prior_runs="110"))
                self.publish(*rows)
                if outcome is None:
                    self.action(500, {"sprt-plan-1": {"plan.json": json.dumps(plan)}},
                                attempt=2, status="in_progress")
                play = self.cli("verify", "--", json.dumps(plan))
                self.action(500, {
                    "sprt-plan-1": {"plan.json": json.dumps(plan)},
                    "sprt-source-1": {"games.pgn": "earlier games"},
                    "sprt-2-2": {"games.pgn": "attempt two range"},
                }, attempt=2, status="in_progress")
                target = self.root / f"record-{outcome}-{competing}"
                record = self.cli("record", "--collect", "--", json.dumps(plan),
                                  str(self.root / "shards"), str(target))
                if outcome == "void" and not competing:
                    self.assertEqual(0, play.returncode, play.stderr)
                    self.assertEqual(0, record.returncode, record.stderr)
                    self.assertTrue((target / "record.tsv").is_file())
                    self.assertEqual("attempt two range", (target / "range.pgn").read_text())
                else:
                    blocker = 501 if competing else 500
                    self.refused(play, f"run {blocker}")
                    self.refused(record, f"run {blocker}")
                    self.assertFalse((target / "record.tsv").exists())

    def test_recovery_uses_second_attempt_after_first_void_then_blocks_fork(self):
        self.action(110, {
            **self.record_artifacts(110, result="void"),
            "sprt-plan-2": {"plan.json": json.dumps(self.fixture_plan(110, attempt=2))},
            "sprt-2-1": {"games.pgn": "games from attempt two"},
        }, attempt=2)
        plan = self.allowed(self.plan(replay="110"))
        self.assertEqual(2, plan["source_attempt"])
        source = self.root / "source/sprt-record"
        self.assertEqual("games from attempt two", (source / "games.pgn").read_text().strip())
        result = self.record(plan)
        self.assertEqual(0, result.returncode, result.stderr)
        self.publish(result.stdout.splitlines()[-1] + "\n")
        self.env["GITHUB_RUN_ID"] = "502"
        shutil.rmtree(self.root / "source")
        continuation = self.allowed(self.plan(previous="110", first=2))
        self.assertEqual(2, continuation["source_attempt"])
        self.publish(result.stdout.splitlines()[-1] + "\n",
                     self.row(501, first=2, result="no verdict yet", prior_runs="110"))
        self.refused(self.plan(previous="110", first=2), "run 501")

    def test_recovery_of_an_unrecorded_replay_preserves_the_original_chain(self):
        self.action(110, {
            "sprt-plan-1": {"plan.json": json.dumps(self.fixture_plan(110))},
            "sprt-1-1": {"games.pgn": "original games"},
        })
        first_recovery = self.fixture_plan(111, replay=True, source_run="110", prior_runs=["110"],
                                           recovery_attempt=1, ranges=[])
        self.action(111, {
            "sprt-plan-1": {"plan.json": json.dumps(first_recovery)},
            "sprt-source-1": {"games.pgn": "original games"},
        })
        plan = self.allowed(self.plan(replay="111"))
        self.assertEqual([["110", 1, "play"]], plan["recovery_chain"])
        replay = self.record(plan)
        self.assertEqual(0, replay.returncode, replay.stderr)
        recovered = replay.stdout.splitlines()[-1] + "\n"
        self.publish(recovered)
        self.env["GITHUB_RUN_ID"] = "502"
        self.allowed(self.plan(previous="110", first=2))
        self.publish(self.row(499, result="no verdict yet", prior_runs="110",
                              detail="replay of run 110. recovery of attempt 1"))
        self.refused(self.plan(replay="111"), "run 110")
        audit_file = self.root / "nested.tsv"
        audit_file.write_text((ROOT / "strength/sprt-records.tsv").read_text()
                              + (recovered + self.row(502, first=2, prior_runs="110"))
                              .replace(REPOSITORY, "fernandobandeira/fisher"))
        audit = self.cli("audit", str(audit_file))
        self.assertEqual(0, audit.returncode, audit.stderr)

    def test_recovered_record_counts_after_original_artifacts_expire(self):
        published = self.row(111, result="pass", prior_runs="110",
                             detail="replay of run 110. recovery of attempt 1")
        self.publish(published)
        self.action(110, {"sprt-plan-1": None, "sprt-1-1": None})
        # The merged recovery covers 110/1. No original artifact or job
        # inventory is needed, and the verdict still prevents another test.
        (self.fixtures / "110-artifacts.json").unlink()
        self.allowed(self.plan(measured=self.b, opponent=self.b))
        self.refused(self.plan(), r"run 110.*pass")

        self.publish(self.row(99, result="void"))
        self.action(110, {"sprt-plan-1": None, "sprt-1-1": None})
        self.action(111, {"sprt-record": {"record.tsv": published}})
        self.allowed(self.plan(measured=self.b, opponent=self.b))
        self.refused(self.plan(), r"run 110.*pass")

        self.action(111, {"sprt-plan-1": {"plan.json": json.dumps(self.fixture_plan(
            111, replay=True, source_run="110", prior_runs=["110"], recovery_attempt=1,
        ))}})
        self.save("110-1-jobs.json", [{
            "total_count": 1, "jobs": [{"id": 1, "name": "plan", "conclusion": "success"}],
        }])
        self.refused(self.plan(measured=self.b, opponent=self.b), r"Missing SPRT history for run 110")

    def test_recovery_refuses_expired_games_even_with_a_retained_plan(self):
        self.action(110, {
            "sprt-plan-1": {"plan.json": json.dumps(self.fixture_plan(110))},
            "sprt-1-1": None,
        })
        self.refused(self.plan(replay="110"), r"run 110.*expired")

    def test_recovery_reuses_plan_after_partial_rerun_without_reusing_playing_ranges(self):
        self.action(110, {
            **self.record_artifacts(110, result="void"),
            "sprt-plan-1": {"plan.json": json.dumps(self.fixture_plan(110, attempt=1))},
            "sprt-1-1": {"games.pgn": "range from attempt one"},
            "sprt-2-1": {"games.pgn": "range from attempt two"},
        }, attempt=2)
        self.jobs(110, 2,
                  ("plan", "success", 1, [("Plan ranges and check any previous games", "success")]),
                  ("Play 1 pairs from opening 1", "failure", 2, [("Play range", "failure")]))
        plan = self.allowed(self.plan(replay="110"))
        self.assertEqual(2, plan["source_attempt"])
        pgn = self.root / "source/sprt-record/games.pgn"
        self.assertEqual("range from attempt two", pgn.read_text().strip())

    def test_L1_bad_inventory_and_unknown_history_fail_closed(self):
        self.action(110, {})
        self.save("110-1-jobs.json", [{
            "total_count": 1, "jobs": [{"id": 1, "name": "plan", "conclusion": "success"}],
        }])
        self.refused(self.plan(), "run 110")
        self.save("110-artifacts.json", [{"total_count": 1, "artifacts": []}])
        self.refused(self.plan(), r"Inconsistent artifact inventory for run 110")
        self.action(110, {}, status="queued")
        self.allowed(self.plan())
        self.action(110, {}, conclusion="cancelled")
        self.save("110-1-jobs.json", [{
            "total_count": 1, "jobs": [{"id": 1, "name": "plan", "conclusion": "cancelled",
                                       "steps": [{"name": "Plan ranges and check any previous games",
                                                  "conclusion": "success"}]}],
        }])
        self.refused(self.plan(), "run 110")
        self.save("110-1-jobs.json", [{
            "total_count": 1, "jobs": [{"id": 1, "name": "plan", "conclusion": "failure",
                                       "steps": [{"name": "Plan ranges and check any previous games",
                                                  "conclusion": "failure"}]}],
        }])
        self.allowed(self.plan())
        (self.fixtures / "runs.json").unlink()
        self.refused(self.plan(), r"history|returned non-zero")

    def qualification(self, name="fresh-q", *, test="gain", view="measured", reads="", expected="fail"):
        return "\t".join((name, "D79", self.a, self.b, test, view, reads, expected)) + "\n"

    def stage_qualifications(self, *rows, dispatch=True):
        self.declarations.write_text(DECLARATIONS + "".join(rows))
        head = self.commit()
        if dispatch:
            self.git(self.repo, "fetch", "-q", "origin")
            self.git(self.repo, "checkout", "-q", "--detach", head)
        return head

    def test_Q1_Q3_Q4_Q5_Q6_fresh_qualification_only_matches_its_declaration(self):
        self.publish(self.row(101))
        self.stage_qualifications(self.qualification(), dispatch=False)
        self.refused(self.plan(qualification="fresh-q"), "fresh-q")
        self.git(self.repo, "fetch", "-q", "origin")
        self.git(self.repo, "checkout", "-q", "--detach", "origin/main")
        plan = self.allowed(self.plan(qualification="fresh-q"))
        self.assertEqual("fail", plan["qualification"]["expected"])
        result = self.record(plan)
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertIn("qualification fresh-q (D79)", result.stdout)
        self.refused(self.plan(qualification="missing"), "missing")
        self.refused(self.plan(qualification="fresh-q", measured=self.b, opponent=self.a), "fresh-q")
        self.refused(self.plan(qualification="fresh-q", test="no-loss"), "fresh-q")
        self.publish(self.row(101), self.row(102, detail="qualification fresh-q (D79)"))
        self.refused(self.plan(qualification="fresh-q"), "run 102")
        self.publish(self.row(101), self.row(102, result="void", detail="qualification fresh-q (D79)"))
        self.allowed(self.plan(qualification="fresh-q"))

    def test_Q2_qualification_replay_matches_reads(self):
        fresh_head = self.stage_qualifications(self.qualification())
        replay_head = self.stage_qualifications(
            self.qualification(), self.qualification("reading", test="no-loss", view="opponent", reads="fresh-q"),
        )
        self.publish(self.row(110, detail="qualification fresh-q (D79)"), self.row(111, result="void"))
        self.action(110, self.record_artifacts(110), head_sha=fresh_head)
        self.refused(self.plan(replay="111", test="no-loss", view="opponent", qualification="reading"),
                     "reading")
        self.refused(self.plan(replay="110", test="no-loss", view="opponent", qualification="reading"),
                     r"reading.*before run 110")
        self.action(110, self.record_artifacts(110), head_sha=replay_head)
        plan = self.allowed(self.plan(replay="110", test="no-loss", view="opponent", qualification="reading"))
        result = self.record(plan)
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertIn("replay of run 110. qualification reading (D79)", result.stdout)

    def test_Q7_Q8_Q9_open_qualification_can_only_continue_its_chain(self):
        head = self.stage_qualifications(self.qualification(), self.qualification("other-q"))
        self.publish(self.row(100), self.row(110, result="no verdict yet", detail="qualification fresh-q (D79)"))
        self.action(110, {"sprt-record": None})
        self.refused(self.plan(qualification="fresh-q"), "run 110")
        self.action(110, self.record_artifacts(110, result="no verdict yet"), head_sha=head)
        self.refused(self.plan(previous="110", first=2, qualification="other-q"), "fresh-q")
        for qualification in ("", "fresh-q"):
            with self.subTest(qualification=qualification):
                plan = self.allowed(self.plan(previous="110", first=2, qualification=qualification))
                self.assertEqual("fresh-q", plan["qualification"]["id"])

    def test_audit_checks_staged_declarations_while_plan_uses_dispatched_commit(self):
        declaration = self.repo / "expectations/sprt-qualifications.tsv"
        declaration.write_text(DECLARATIONS + self.qualification())
        self.git(self.repo, "add", str(declaration))
        self.refused(self.plan(qualification="fresh-q"), "Unknown SPRT qualification fresh-q")
        audit_file = self.root / "declared.tsv"
        extra = self.row(90000000000) + self.row(90000000001, detail="qualification fresh-q (D79)")
        audit_file.write_text((ROOT / "strength/sprt-records.tsv").read_text()
                              + extra.replace(REPOSITORY, "fernandobandeira/fisher"))
        audit = self.cli("audit", str(audit_file))
        self.assertEqual(0, audit.returncode, audit.stderr)
        self.env["GITHUB_SHA"] = self.b
        self.git(self.repo, "commit", "-q", "-m", "declare qualification")
        self.refused(self.plan(qualification="fresh-q"), "Unknown SPRT qualification fresh-q")
        self.env["GITHUB_SHA"] = self.git(self.repo, "rev-parse", "HEAD")
        self.allowed(self.plan(qualification="fresh-q"))

    def test_U1_to_U5_audit_protects_original_prefix_and_checks_appended_rows(self):
        original = (ROOT / "strength/sprt-records.tsv").read_text()
        path = self.root / "audit.tsv"
        path.write_text(original)
        self.assertEqual(0, self.cli("audit", str(path)).returncode)
        prefix = original.splitlines(keepends=True)
        prefix[1], prefix[2] = prefix[2], prefix[1]
        for modified in ("".join(prefix), original.replace("2026-11-27", "2026-11-26", 1),
                         "".join(prefix[:1] + prefix[2:]), original + original.splitlines(keepends=True)[1]):
            with self.subTest(modified=modified[-90:]):
                path.write_text(modified)
                self.assertNotEqual(0, self.cli("audit", str(path)).returncode)
        def published_row(*args, **kwargs):
            return self.row(*args, **kwargs).replace(REPOSITORY, "fernandobandeira/fisher")

        row = published_row(90000000000)
        path.write_text(original + row + published_row(90000000001))
        self.refused(self.cli("audit", str(path)), r"90000000001.*90000000000")
        self.stage_qualifications(self.qualification())
        good = [
            published_row(90000000001, detail="qualification fresh-q (D79)"),
            published_row(90000000001, result="void"),
        ]
        for second in good:
            path.write_text(original + row + second)
            self.assertEqual(0, self.cli("audit", str(path)).returncode)
        recovery = published_row(90000000001, result="no verdict yet",
                            detail="replay of run 90000000000. recovery of attempt 1",
                            prior_runs="90000000000")
        path.write_text(original + recovery + published_row(90000000002, first=2, prior_runs="90000000000"))
        self.assertEqual(0, self.cli("audit", str(path)).returncode)
        path.write_text(original + row + recovery)
        self.refused(self.cli("audit", str(path)), r"90000000001.*90000000000")
        path.write_text(original + published_row(90000000000, result="void")
                        + published_row(90000000000, attempt=2, test="no-loss"))
        self.refused(self.cli("audit", str(path)), r"90000000000.*changed.*attempt 1")

    def keep_plan(self, run, *, games=None, **changes):
        plan = self.fixture_plan(run, **changes)
        artifacts = {"sprt-plan-1": {"plan.json": json.dumps(plan)}}
        if games is not None:
            game_artifact = "sprt-source-1" if plan["replay"] else f"sprt-1-{plan['first']}"
            artifacts[game_artifact] = {"games.pgn": games}
        self.action(run, artifacts)

    def review_history(self, name, *, test, view):
        open_result = "no verdict yet"
        playing = "Play 1 pairs from opening 1"
        planning = "Plan ranges and check any previous games"
        if name in {"pending", "recovered", "continued"}:
            self.keep_plan(110, games="original games")
            self.keep_plan(500, games="original games", source_run="110", prior_runs=["110"],
                           replay=True, recovery_attempt=1, ranges=[])
            if name != "pending":
                recovery = self.row(501, result=open_result, prior_runs="110 500",
                                    detail="replay of run 500. recovery of replay attempt 1. "
                                           "earlier recoveries 110:1:play")
                rows = [recovery]
                if name == "continued":
                    rows.append(self.row(502, result=open_result, first=2, prior_runs="110"))
                self.publish(*rows)
            return
        if name in {"siblings", "void-only", "void-and-open"}:
            rows = [self.row(110, result=open_result)]
            self.action(110, self.record_artifacts(110, result=open_result))
            for run in (111, 112):
                if name == "void-only" and run == 112:
                    continue
                result = "void" if run == 111 and name != "siblings" else open_result
                self.action(run, self.record_artifacts(run, result=result, source_run="110",
                                                       prior_runs=["110"], first=2))
                if name != "siblings":
                    rows.append(self.row(run, result=result, first=2, prior_runs="110"))
            self.publish(*rows)
            return
        if name == "switched":
            self.publish(self.row(110))
            self.keep_plan(111, games="original games", replay=True, source_run="110",
                           prior_runs=["110"], ranges=[], test=test, opponent_view=view == "opponent")
            return
        if name in {"void-and-pass", "void-and-void"}:
            self.publish(self.row(110, result="void"))
            self.action(110, self.record_artifacts(110, result=name.removeprefix("void-and-")))
            return
        if name in {"retry-pass", "retry-missing", "retry-played", "new-plan"}:
            result = {"retry-pass": "pass", "retry-played": "void", "new-plan": "void"}.get(name)
            if result:
                self.publish(self.row(110, result=result))
            artifacts = {
                "sprt-plan-1": {"plan.json": json.dumps(self.fixture_plan(110, attempt=1))},
                "sprt-1-1": {"games.pgn": "attempt one"},
            }
            if name == "retry-played":
                artifacts["sprt-2-1"] = {"games.pgn": "attempt two"}
            self.action(110, artifacts, attempt=2, conclusion="failure")
            self.jobs(110, 2,
                      ("plan", "success", 2 if name == "new-plan" else 1, [(planning, "success")]),
                      (playing, "success", 2 if name == "retry-played" else 1, [("Play range", "success")]),
                      ("record", "failure", 2, []))
            return
        if name in {"q-open", "q-final"}:
            head = self.stage_qualifications(
                self.qualification(expected="pass"),
                self.qualification("reading", test="no-loss", view="opponent", reads="fresh-q"),
            )
            tag = "qualification fresh-q (D79)"
            rows = [self.row(110, result=open_result, detail=tag)]
            self.action(110, self.record_artifacts(110, result=open_result), head_sha=head)
            if name == "q-final":
                rows.append(self.row(111, first=2, prior_runs="110", detail=tag))
                self.action(111, self.record_artifacts(111, source_run="110", prior_runs=["110"],
                                                       first=2), head_sha=head)
            self.publish(*rows)
            return
        artifacts = {}
        if name in {"range-only", "cancelled-range", "cancelled-expired"}:
            artifacts["sprt-1-1"] = None if name == "cancelled-expired" else {"games.pgn": "played"}
        conclusion = "success"
        jobs = []
        if name.startswith("cancelled-"):
            conclusion = "cancelled"
        elif name == "plan-refused":
            conclusion = "failure"
            jobs = [("plan", "failure", 1, [(planning, "failure")])]
        elif name == "upload-failed":
            conclusion = "failure"
            jobs = [
                ("plan", "failure", 1, [(planning, "success"),
                                        ("Save the requested range for recovery", "success"),
                                        ("Run actions/upload-artifact@fixture", "failure")]),
                ("play", "skipped", 1, []),
                ("record", "skipped", 1, []),
            ]
        else:
            self.assertIn(name, {"range-only", "empty-success"})
        self.action(110, artifacts, conclusion=conclusion)
        self.jobs(110, 1, *jobs)

    def review_audit(self, name, run, source, first, count, test, view):
        # Use the real historical prefix followed by this scenario's records.
        detail = f"replay of run {source}"
        if name.startswith("q-"):
            detail += ". qualification reading (D79)"
            result = "fail"
        elif name == "switched":
            detail += ". recovery of replay attempt 1"
            result = "no verdict yet"
        else:
            detail += ". recovery of attempt 1"
            result = "pass"
        lineage = "110" if source == "110" else f"110 {source}"
        row = self.row(run, result=result, detail=detail, first=first, pairs_requested=count,
                       test=test, view=view, prior_runs=lineage)
        added = self.ledger.read_text().removeprefix(HEADER) + row
        path = self.root / "review.tsv"
        path.write_text((ROOT / "strength/sprt-records.tsv").read_text()
                        + added.replace(REPOSITORY, "fernandobandeira/fisher"))
        return self.cli("audit", str(path))

    def test_review_history_matrix(self):
        expectations = ROOT / "expectations/sprt-history.tsv"
        rows = csv.DictReader((line for line in expectations.read_text().splitlines()
                               if not line.startswith("#")), delimiter="\t")
        prepared = None
        for case in rows:
            name, operation, run, source, first, count, test, view, expected, blocker = case.values()
            with self.subTest(**case):
                history = (name, test, view) if name == "switched" else name
                if history != prepared:
                    if prepared is not None:
                        self.prepare_fixture()
                    self.review_history(name, test=test, view=view)
                    prepared = history
                self.env["GITHUB_RUN_ID"] = run
                first, count = int(first), int(count)
                if operation == "audit":
                    result = self.review_audit(name, run, source, first, count, test, view)
                else:
                    result = self.plan(
                        previous=source if operation == "continue" else "",
                        replay=source if operation == "replay" else "",
                        qualification="reading" if name.startswith("q-") else "",
                        measured=self.b if operation == "other" else self.a,
                        opponent=self.b, first=first, count=count, test=test, view=view,
                    )
                if expected == "refuse":
                    pattern = f"run {blocker}\\b" if blocker != "-" else "qualification"
                    if name == "retry-pass":
                        pattern += r" attempt 1.*pass"
                    self.refused(result, pattern)
                elif operation == "audit":
                    self.assertEqual(0, result.returncode, result.stderr)
                else:
                    plan = self.allowed(result)
                    if name == "retry-played" and operation == "replay":
                        self.assertEqual(2, plan["source_attempt"])
                        games = self.root / "source/sprt-record/games.pgn"
                        self.assertEqual("attempt two", games.read_text().strip())

    def test_failed_upload_and_empty_cancellation_do_not_permit_a_rerun(self):
        for history in ("upload-failed", "cancelled-empty", "checkout-failed", "source-upload", "source-save"):
            with self.subTest(history=history):
                self.prepare_fixture()
                if history in ("upload-failed", "cancelled-empty"):
                    self.review_history(history, test="gain", view="measured")
                else:
                    self.incomplete_attempt(history)
                self.runs[-1].update(run_attempt=2, status="in_progress", conclusion=None)
                self.save_runs()
                self.env.update(GITHUB_RUN_ID="110", GITHUB_RUN_ATTEMPT="2")
                self.refused(self.plan(), r"Cannot rerun run 110 attempt 2.*attempt 1 has no recorded void")

    def incomplete_attempt(self, name):
        planning = "Plan ranges and check any previous games"
        checkout = "Run actions/checkout@fixture"
        upload = "Run actions/upload-artifact@fixture"
        save = "Save the requested range for recovery"
        playing = "Play 1 pairs from opening 1"
        if name.startswith("partial-") or name == "malformed-record":
            attempt = 2 if name == "partial-retry" else 1
            plan = self.fixture_plan(110, attempt=1)
            partial = {"plan.json": json.dumps(plan), "games.pgn": "joined games",
                       "range.pgn": "joined range", "judge.txt": "Result: pass"}
            artifacts = {
                "sprt-plan-1": {"plan.json": json.dumps(plan)},
                "sprt-1-1": None if name == "partial-expired" else {"games.pgn": "attempt one"},
            }
            if name == "malformed-record":
                partial["record.tsv"] = self.row(110, first=0)
            if attempt == 2:
                artifacts.update(self.record_artifacts(110, result="void"))
                artifacts["sprt-2-1"] = {"games.pgn": "attempt two"}
            artifacts["sprt-record" if attempt == 1 else "sprt-record-2"] = partial
            self.action(110, artifacts, attempt=attempt, conclusion="failure")
            self.jobs(110, attempt,
                      ("plan", "success", 1, [(checkout, "success"), (planning, "success"),
                                              (save, "success"), (upload, "success")]),
                      ("tables", "skipped", attempt, []),
                      (playing, "success", attempt, [("Play range", "success")]),
                      ("record", "failure", attempt, []))
            return

        jobs = [("tables", "skipped", 1, []), ("play", "skipped", 1, []),
                ("record", "skipped", 1, [])]
        artifacts = {}
        conclusion = "failure"
        if name.startswith("checkout-"):
            jobs.append(("plan", "failure", 1, [(checkout, "failure"), (planning, "skipped"),
                                               (upload, "skipped"), (save, "skipped"),
                                               (upload, "skipped")]))
            if name == "checkout-played":
                jobs[1] = (playing, "success", 1, [("Play range", "success")])
        else:
            self.assertTrue(name.startswith("source-"))
            self.publish(self.row(109, result="void"))
            artifacts["sprt-source-1"] = {"games.pgn": "games copied from 109"}
            if name == "source-range":
                artifacts["sprt-1-1"] = {"games.pgn": "new games"}
            elif name == "source-expired":
                artifacts["sprt-1-1"] = None
            elif name == "source-plan":
                plan = self.fixture_plan(110, attempt=1, replay=True, source_run="109",
                                         prior_runs=["109"], recovery_attempt=1, ranges=[])
                artifacts["sprt-plan-1"] = {"plan.json": json.dumps(plan)}
            elif name == "source-record":
                artifacts.update(self.record_artifacts(110))
            if name == "source-success":
                conclusion = "success"
            if name != "source-unknown":
                saved = "failure" if name == "source-save" else "success"
                uploaded = "skipped" if saved == "failure" else conclusion
                jobs.append(("plan", conclusion, 1, [
                    (checkout, "success"), (planning, "success"), (upload, "success"),
                    (save, saved), (upload, uploaded),
                ]))
        self.action(110, artifacts, conclusion=conclusion)
        self.jobs(110, 1, *jobs)

    def test_incomplete_attempts(self):
        expectations = ROOT / "expectations/sprt-incomplete-attempts.tsv"
        rows = csv.DictReader((line for line in expectations.read_text().splitlines()
                               if not line.startswith("#")), delimiter="\t")
        for case in rows:
            name, operation, run, source, first, count, test, view, expected, blocker = case.values()
            with self.subTest(**case):
                self.prepare_fixture()
                self.incomplete_attempt(name)
                self.env["GITHUB_RUN_ID"] = run
                result = self.plan(
                    replay=source if operation == "replay" else "",
                    measured=self.b if operation == "other" else self.a,
                    first=int(first), count=int(count), test=test, view=view,
                )
                if expected == "refuse":
                    pattern = rf"run {blocker}\b"
                    if name == "partial-expired":
                        pattern += r".*expired"
                    elif name == "partial-record":
                        pattern += r".*recover it by replay"
                    self.refused(result, pattern)
                else:
                    plan = self.allowed(result)
                    if operation == "replay":
                        attempt = 2 if name == "partial-retry" else 1
                        self.assertEqual(attempt, plan["source_attempt"])
                        self.assertEqual(attempt, plan["recovery_attempt"])
                        self.assertEqual([], plan["ranges"])
                        games = self.root / "source/sprt-record/games.pgn"
                        original_games = "attempt two" if attempt == 2 else "attempt one"
                        self.assertEqual(original_games, games.read_text().strip())

    def test_partial_archive_does_not_confirm_a_committed_void(self):
        self.incomplete_attempt("partial-record")
        self.publish(self.row(110, result="void"))
        self.refused(self.plan(), r"run 110 attempt 1.*no record.tsv.*committed void")

    def test_replay_refuses_partial_archive_without_original_ranges(self):
        self.incomplete_attempt("partial-record")
        path = self.fixtures / "110-artifacts.json"
        [page] = json.loads(path.read_text())
        page["artifacts"] = [artifact for artifact in page["artifacts"] if artifact["name"] != "sprt-1-1"]
        page["total_count"] = len(page["artifacts"])
        self.save(path.name, [page])
        self.refused(self.plan(replay="110"), r"run 110 attempt 1.*expired or are missing")
