"""Offline authority for one scheduled nightly mutation attempt."""

from contextlib import contextmanager
from dataclasses import asdict, dataclass
from datetime import date, timedelta
import json
import os
from pathlib import Path
import re
import runpy
import sqlite3
from typing import Optional

CRONS = ("23 1 * * *", "41 3 * * *", "29 5 * * *")
CLOCKS = ("01:23", "03:41", "05:29")
PARTS = 16
POLICY = {"selection_time": CLOCKS[0], "deadline_minutes": 90,
          "retry_offsets_minutes": [138, 246]}
WORKFLOW_PATH = ".github/workflows/nightly-mutation-shadow.yml"
CALENDAR = runpy.run_path(str(Path(__file__).with_name("nightly-mutation-calendar")))


@dataclass(frozen=True)
class Workflow:
    repository_id: int
    repository: str
    workflow_id: int
    path: str
    sha256: str


@dataclass(frozen=True)
class Run:
    workflow: Workflow
    run_id: int
    run_attempt: int
    event: str
    cron: str
    revision: str


@dataclass(frozen=True)
class Occurrence:
    night: str
    slot: int
    run: Run


@dataclass(frozen=True)
class Admission:
    occurrence: Occurrence
    at: str
    main_revision: str
    main_tree: str

    @property
    def selected(self):
        return self.occurrence.run.revision == self.main_revision

    @property
    def status(self):
        return "selected" if self.selected else "unknown"

    def calendar_selection(self):
        if not self.selected:
            return None
        run = self.occurrence.run
        return {"run_id": run.run_id, "run_attempt": run.run_attempt,
                "revision": self.main_revision, "tree": self.main_tree,
                "at": self.at, "main_tip_verified": True}


@dataclass(frozen=True)
class Snapshot:
    now: str
    occurrence: Optional[Occurrence]
    main_revision: str
    main_tree: str
    attempts: list
    # True only after reconciling known attempts, reservations and retained findings.
    clear: bool


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def valid_sha(value, digits=40):
    return isinstance(value, str) and re.fullmatch(rf"[0-9a-f]{{{digits}}}", value) is not None


def identity(run):
    return run.run_id, run.run_attempt


def validate_run(run):
    workflow = run.workflow
    require(all(type(number) is int and number > 0
                for number in (*identity(run), workflow.repository_id, workflow.workflow_id)),
            "Invalid run, attempt, repository or workflow ID.")
    require(workflow.path == WORKFLOW_PATH and valid_sha(workflow.sha256, 64)
            and isinstance(workflow.repository, str)
            and re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", workflow.repository),
            "Invalid reviewed workflow identity.")
    require(valid_sha(run.revision), "Invalid event revision.")


def window(occurrence):
    day = date.fromisoformat(occurrence.night)
    require(day.isoformat() == occurrence.night and type(occurrence.slot) is int
            and 0 <= occurrence.slot < len(CLOCKS), "Invalid occurrence.")
    slot = occurrence.slot
    start = f"{day.isoformat()}T{CLOCKS[slot]}:00Z"
    if slot + 1 < len(CLOCKS):
        end = f"{day.isoformat()}T{CLOCKS[slot + 1]}:00Z"
    else:
        end = f"{(day + timedelta(days=1)).isoformat()}T{CLOCKS[0]}:00Z"
    require(occurrence.run.cron == CRONS[slot], "Cron differs from the authenticated slot.")
    return start, end


def check_consumer(current, admission):
    """Use a fresh current identity and a committed admission from the authority."""
    validate_run(current)
    require(current.event == "schedule" and current.run_attempt == 1
            and current == admission.occurrence.run, "Admission belongs to another run or attempt.")
    start, end = window(admission.occurrence)
    CALENDAR["parse_instant"](admission.at, "admission")
    require(start <= admission.at < end and admission.selected and valid_sha(admission.main_tree),
            "No selected checkout for this occurrence.")
    return admission.main_revision, admission.main_tree


def physical_name(run, part):
    require(type(part) is int and 0 <= part < PARTS
            and all(type(number) is int and number > 0 for number in identity(run)),
            "Invalid upload identity.")
    return f"nightly-mutation-{run.run_id}-{run.run_attempt}-part-{part}"


def observe(first_night, now, attempts):
    """Independent reader. The expected night exists even with no deliveries."""
    return CALENDAR["report"]({"policy": {**POLICY, "first_night": first_night},
                               "now": now, "attempts": attempts})


def decode(raw):
    data = json.loads(raw)
    occurrence = data.pop("occurrence")
    run = occurrence.pop("run")
    workflow = Workflow(**run.pop("workflow"))
    return Admission(Occurrence(run=Run(workflow=workflow, **run), **occurrence), **data)


@contextmanager
def journal(path):
    path = Path(path).absolute()
    owner = path.parent.stat()
    require(owner.st_uid == os.getuid() and not owner.st_mode & 0o077 and not path.is_symlink(),
            "Use an owner-only directory for the offline authority.")
    db = sqlite3.connect(path.as_uri() + "?mode=rw", uri=True)
    try:
        with db:
            yield db
    finally:
        db.close()


def initialize(path, first_night, workflow):
    """Create the single authority explicitly. Admission never creates a new journal."""
    observe(first_night, f"{first_night}T{CLOCKS[0]}:00Z", [])
    validate_run(Run(workflow, 1, 1, "schedule", CRONS[0], "0" * 40))
    path = Path(path)
    path.touch(mode=0o600, exist_ok=False)
    with journal(path) as db:
        db.executescript("""
            CREATE TABLE authority (first_night TEXT NOT NULL, workflow TEXT NOT NULL, now TEXT);
            CREATE TABLE admissions (
                night TEXT NOT NULL, slot INTEGER NOT NULL, run_id INTEGER NOT NULL UNIQUE,
                receipt TEXT NOT NULL, PRIMARY KEY (night, slot)
            );
        """)
        db.execute("INSERT INTO authority VALUES (?, ?, NULL)",
                   (first_night, json.dumps(asdict(workflow), sort_keys=True)))


def read_admission(path, current):
    with journal(path) as db:
        row = db.execute("SELECT receipt FROM admissions WHERE run_id = ?", (current.run_id,)).fetchone()
    require(row is not None, "No committed admission for this run.")
    receipt = decode(row[0])
    check_consumer(current, receipt)
    return receipt


def reconcile(snapshot, first_night, current, records, scope):
    # A verified unadmitted current candidate is not prior work. Nothing else
    # is removed here, including a live attempt whose result has been published.
    report = observe(first_night, snapshot.now, snapshot.attempts)
    attempts = []
    for row in snapshot.attempts:
        if (row["run_id"], row["run_attempt"]) != identity(current):
            attempts.append(row)
        elif (row["selection"] is not None or row["result"] is not None or row["ended"]
              or row["first_execution_at"] is not None
              or (row["night"], row["slot"]) not in ((None, None), scope)):
            return "candidate-already-observed"
    by_run = {(row["run_id"], row["run_attempt"]): row for row in attempts}
    for receipt in records:
        occurrence = receipt.occurrence
        row = by_run.get(identity(occurrence.run))
        if (row is None or (row["night"], row["slot"]) != (occurrence.night, occurrence.slot)
                or row["selection"] != receipt.calendar_selection()):
            return "unreconciled-admission"
        if not receipt.selected and (row["first_execution_at"] is not None or row["result"] is not None):
            return "unreconciled-admission"
    if any(not row["ended"] for row in attempts) or report["unconfirmed"]:
        return "prior-attempt-unsettled"
    if any(item["night"] == scope[0] and item["status"] in ("passed", "failed")
           for item in report["nights"]):
        return "night-conclusive"
    if any((row["night"], row["slot"]) == scope for row in attempts):
        return "slot-used"
    return None


def admit(path, current, acquire):
    """Return (reason, receipt). Acquire the trusted read inside the write lock."""
    validate_run(current)
    if current.event != "schedule" or current.run_attempt != 1:
        return "rerun-or-event", None
    with journal(path) as db:
        db.execute("BEGIN IMMEDIATE")
        first_night, reviewed, last_read = db.execute("SELECT * FROM authority").fetchone()
        if current.workflow != Workflow(**json.loads(reviewed)):
            return "workflow-drift", None
        snapshot = acquire()
        CALENDAR["parse_instant"](snapshot.now, "observation")
        if last_read is not None and snapshot.now < last_read:
            return "stale-observation", None
        occurrence = snapshot.occurrence
        if occurrence is not None:
            require(occurrence.run == current, "Occurrence belongs to another run or attempt.")
            start, end = window(occurrence)
        # A trusted read can close a slot even while reconciliation holds admission.
        db.execute("UPDATE authority SET now = ?", (snapshot.now,))
        if snapshot.clear is not True:
            return "reconciliation-hold", None
        if occurrence is None:
            return "unknown-night", None
        if occurrence.night < first_night or not start <= snapshot.now < end:
            return "expired-or-not-due", None
        require(valid_sha(snapshot.main_revision) and valid_sha(snapshot.main_tree),
                "Invalid fresh main observation.")
        scope = (occurrence.night, occurrence.slot)
        rows = db.execute("SELECT night, slot, run_id, receipt FROM admissions").fetchall()
        if any((night, slot) == scope or run_id == current.run_id for night, slot, run_id, _ in rows):
            return "slot-or-run-used", None
        reason = reconcile(snapshot, first_night, current, [decode(row[3]) for row in rows], scope)
        if reason is not None:
            return reason, None
        receipt = Admission(occurrence, snapshot.now, snapshot.main_revision, snapshot.main_tree)
        db.execute("INSERT INTO admissions VALUES (?, ?, ?, ?)",
                   (*scope, current.run_id, json.dumps(asdict(receipt), sort_keys=True)))
    return ("selected" if receipt.selected else "main-drift"), receipt
