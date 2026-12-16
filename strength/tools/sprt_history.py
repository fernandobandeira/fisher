"""Read SPRT history and apply the rules shared by dispatch and audit."""

from __future__ import annotations

import csv
from dataclasses import dataclass, replace
from hashlib import sha256
import re

from sprt_statistic import MAX_PAIRS, SPRT_BOUNDS


RUN_ID = re.compile(r"[1-9][0-9]*")
COMMIT = re.compile(r"[0-9a-f]{40}")
IDENTIFIER = r"[A-Za-z0-9][A-Za-z0-9_-]*"
VERDICTS = {"pass", "fail", "inconclusive"}
OPEN = "no verdict yet"
RESULTS = VERDICTS | {OPEN}
QUALIFICATION_FIELDS = ("id", "decision", "measured", "opponent", "test", "view", "reads", "expected")
HISTORICAL_BYTES = 5490
HISTORICAL_SHA256 = "878fa67c090aab6e937f06e3e786681b29fa7f016b18cd892e48c33d336ab436"


@dataclass(frozen=True)
class Entry:
    run: str
    attempt: int
    measured: str
    opponent: str
    test: str
    view: str
    first: int
    count: int
    prior_runs: tuple
    result: str | None = None
    source_run: str = ""
    replay: bool = False
    qualification: str = ""
    decision: str = ""
    recovery_attempt: int = 0
    recovery_source_replay: bool = False
    recovery_chain: tuple = ()
    syzygy: str = ""

    @property
    def key(self):
        return self.run, self.attempt

    @property
    def pair(self):
        return frozenset((self.measured, self.opponent))

    @property
    def match(self):
        return self.measured, self.opponent, self.test, self.view

    @property
    def label(self):
        return f"run {self.run} attempt {self.attempt}"

    @property
    def request(self):
        return (self.match, self.first, self.count, self.prior_runs, self.replay, self.syzygy,
                self.qualification, self.recovery_attempt, self.recovery_source_replay,
                self.recovery_chain)

    def validate(self):
        if (not RUN_ID.fullmatch(self.run) or self.attempt < 1
                or not COMMIT.fullmatch(self.measured) or not COMMIT.fullmatch(self.opponent)
                or self.test not in SPRT_BOUNDS or self.view not in ("measured", "opponent")
                or not 1 <= self.first <= self.first + self.count - 1 <= MAX_PAIRS
                or any(not RUN_ID.fullmatch(run) or int(run) >= int(self.run) for run in self.prior_runs)
                or len(set(self.prior_runs)) != len(self.prior_runs) or self.run in self.prior_runs
                or self.source_run != (self.prior_runs[-1] if self.prior_runs else "")
                or bool(self.source_run) != (self.replay or self.first > 1)
                or (self.replay and self.first != 1)
                or (self.view == "opponent" and not self.replay)
                or (self.recovery_attempt and (not self.replay or self.recovery_attempt < 1))
                or (self.recovery_source_replay and not self.recovery_attempt)
                or (self.recovery_chain and not self.recovery_source_replay)
                or any(attempt < 1 or kind not in ("play", "replay")
                       for _, attempt, kind in self.recovery_chain)
                or tuple(run for run, _, _ in self.recovery_chain)
                != tuple(reversed(self.prior_runs[:-1]))[:len(self.recovery_chain)]
                or any(kind != "replay" for _, _, kind in self.recovery_chain[:-1])
                or (self.syzygy and not re.fullmatch(r"[0-9a-f]{64}", self.syzygy))):
            raise ValueError(f"Invalid SPRT history for {self.label}.")
        return self


def tsv_rows(contents, header):
    rows = list(csv.reader(contents.splitlines(keepends=True), delimiter="\t", strict=True))
    if not rows or tuple(rows[0]) != tuple(header) or any(len(row) != len(header) for row in rows):
        raise ValueError("Invalid SPRT TSV header or row.")
    return [dict(zip(header, row)) for row in rows[1:]]


def qualifications(contents):
    entries = {}
    for entry in tsv_rows(contents, QUALIFICATION_FIELDS):
        name = entry["id"]
        if (not re.fullmatch(IDENTIFIER, name) or name in entries
                or not re.fullmatch(r"D[1-9][0-9]*", entry["decision"])
                or not COMMIT.fullmatch(entry["measured"]) or not COMMIT.fullmatch(entry["opponent"])
                or entry["test"] not in SPRT_BOUNDS or entry["expected"] not in VERDICTS
                or entry["view"] not in ("measured", "opponent")
                or (entry["view"] == "opponent" and not entry["reads"])):
            raise ValueError(f"Invalid SPRT qualification {name!r}.")
        entries[name] = entry
    for name, entry in entries.items():
        if reads := entry["reads"]:
            if reads not in entries or entries[reads]["reads"]:
                raise ValueError(f"Qualification {name} must read a declared fresh match.")
    return entries


def from_plan(plan, run, attempt):
    qualifier = plan.get("qualification") or {}
    if (plan["run"] != run or plan.get("attempt", attempt) > attempt
            or type(plan["replay"]) is not bool or type(plan["opponent_view"]) is not bool):
        raise ValueError(f"The saved plan does not belong to run {run} attempt {attempt}.")
    return Entry(
        run, attempt, plan["measured"], plan["opponent"], plan["test"],
        "opponent" if plan["opponent_view"] else "measured", plan["first"], plan["count"],
        tuple(plan["prior_runs"]), source_run=plan["source_run"], replay=plan["replay"],
        qualification=qualifier.get("id", ""), decision=qualifier.get("decision", ""),
        recovery_attempt=plan.get("recovery_attempt", 0),
        recovery_source_replay=plan.get("recovery_source_replay", False),
        recovery_chain=tuple(tuple(link) for link in plan.get("recovery_chain", ())),
        syzygy=plan.get("syzygy", ""),
    ).validate()


def from_record(row, server, repository):
    url = f"{server}/{repository}/actions/runs/"
    link = re.fullmatch(re.escape(url) + r"([1-9][0-9]*)(?:/attempts/([1-9][0-9]*))?", row["run"])
    if not link or row["result"] not in RESULTS | {"void"}:
        raise ValueError(f"Invalid SPRT result or Actions URL in {row['run']}.")
    details = row["detail"].split(". ")
    replay = re.fullmatch(r"replay of run ([1-9][0-9]*)", details[0])
    details = details[bool(replay):]
    recovery = re.fullmatch(r"recovery of (replay )?attempt ([1-9][0-9]*)", details[0]) if details else None
    details = details[bool(recovery):]
    chain = []
    if details and details[0].startswith("earlier recoveries "):
        for part in details.pop(0).removeprefix("earlier recoveries ").split():
            run, attempt, kind = part.split(":")
            chain.append((run, int(attempt), kind))
    qualification = re.fullmatch(rf"qualification ({IDENTIFIER}) \((D[1-9][0-9]*)\)", details[0]) if details else None
    syzygy = re.fullmatch(r"Syzygy 3–5-piece tables \(manifest ([0-9a-f]{64})\)", details[-1]) if details else None
    prior = tuple(row["prior_runs"].split())
    if (replay and (not prior or replay[1] != prior[-1])) or (recovery and not replay):
        raise ValueError(f"Invalid replay lineage in {row['run']}.")
    return Entry(
        link[1], int(link[2] or 1), row["measured"], row["opponent"], row["test"], row["view"],
        int(row["first"]), int(row["pairs_requested"]), prior, row["result"],
        prior[-1] if prior else "", bool(replay), qualification[1] if qualification else "",
        qualification[2] if qualification else "", int(recovery[2]) if recovery else 0,
        bool(recovery and recovery[1]), tuple(chain), syzygy[1] if syzygy else "",
    ).validate()


def earlier_recoveries(source):
    if not source or not source.recovery_attempt:
        return ()
    kind = "replay" if source.recovery_source_replay else "play"
    return ((source.source_run, source.recovery_attempt, kind), *source.recovery_chain)


def missing_source(entry, history):
    prior = entry.prior_runs[:-1]
    replay = entry.recovery_source_replay
    first = 1
    if prior and not replay:
        predecessor = source_entry(history, prior[-1])
        first = predecessor.first + predecessor.count
    tail = entry.recovery_chain
    return replace(entry, run=entry.source_run, attempt=entry.recovery_attempt, first=first,
                   count=entry.count - first + 1, prior_runs=prior, result=None,
                   source_run=prior[-1] if prior else "", replay=replay,
                   recovery_attempt=tail[0][1] if tail else 0,
                   recovery_source_replay=bool(tail and tail[0][2] == "replay"),
                   recovery_chain=tail[1:]).validate()


def effective_history(history):
    entries = history.copy()
    recoveries = sorted((entry for entry in history.values() if entry.recovery_attempt),
                        key=lambda entry: (int(entry.run), entry.attempt))
    for recovery in recoveries:
        entry = entries[recovery.key]
        while entry.recovery_attempt and entry.result is not None:
            key = entry.source_run, entry.recovery_attempt
            source = entries.get(key)
            if source and source.result in RESULTS:
                break
            if source is None:
                source = missing_source(entry, entries)
            entry = entries[key] = replace(source, result=entry.result)
    return entries


def source_entry(history, run):
    entries = [entry for entry in history.values() if entry.run == run]
    if not entries:
        raise ValueError(f"No verified plan or retained public record for run {run}.")
    # Prefer the attempt that has a verdict or can be continued. Otherwise
    # use the latest attempt, including an attempt still awaiting recovery.
    return max(entries, key=lambda entry: (entry.result in RESULTS, entry.attempt))


def retry(entry, history, later_history):
    attempts = []
    for attempt in range(1, entry.attempt):
        key = entry.run, attempt
        earlier = history.get(key)
        # A later recovery can establish that this same run was eligible
        # to retry. It does not supply results for the original request.
        if (earlier is None or earlier.result is None) and later_history:
            recovered = later_history.get(key)
            if recovered is not None and recovered.result == "void":
                earlier = recovered
        if earlier is None or earlier.result != "void":
            reason = "has no recorded void; recover missing records by replay"
            if earlier and earlier.result is not None:
                reason = f"recorded {earlier.result}"
            raise ValueError(f"Cannot rerun {entry.label}: run {entry.run} attempt {attempt} {reason}.")
        attempts.append(earlier)
    return attempts


def block_on(entry):
    if entry.result is None:
        raise ValueError(f"{entry.label} has no record; recover it by replay.")
    if entry.result == OPEN:
        raise ValueError(f"{entry.label} has no verdict yet; continue its chain. "
                         "If kept games expired, consult the retained public record in strength/records/sprt-records.tsv.")
    raise ValueError(f"{entry.label} already recorded {entry.result} for these revisions.")


def block_on_latest(entries):
    blocker = max(entries, key=lambda entry: (entry.result in VERDICTS, entry.result is None,
                                              int(entry.run), entry.attempt), default=None)
    if blocker:
        block_on(blocker)


def match_qualification(entry, declarations, source, history, recovering):
    recovery = bool(recovering)
    name = entry.qualification
    inherited = source.qualification if source and (not entry.replay or recovery) else ""
    if source and (not entry.replay or recovery):
        if name and name != inherited:
            raise ValueError(f"{source.label} must keep its original qualification {inherited or '(none)'}.")
        name = inherited
    if not name:
        return None
    declaration = declarations.get(name)
    if declaration is None:
        raise ValueError(f"Unknown SPRT qualification {name} at the dispatched commit.")
    if inherited and source.decision != declaration["decision"]:
        raise ValueError(f"The declaration of qualification {name} changed since {source.label}.")
    if tuple(declaration[field] for field in ("measured", "opponent", "test", "view")) != entry.match:
        raise ValueError(f"Dispatch does not match qualification {name}.")
    if not recovery and entry.replay:
        original = declarations.get(declaration["reads"])
        if (not original or source.qualification != original["id"] or source.decision != original["decision"]
                or source.result not in VERDICTS or source.replay):
            raise ValueError(f"Source run {entry.source_run} does not match reads for qualification {name}.")
    elif not recovery and declaration["reads"]:
        raise ValueError(f"Qualification {name} requires replaying its declared source.")
    blockers = []
    for earlier in active_history(history):
        if earlier.qualification != name:
            continue
        if earlier.key in recovering:
            continue
        if source and earlier.key == source.key and earlier.result == OPEN and not entry.replay:
            continue
        if source and (not entry.replay or recovery) and earlier.result == OPEN and earlier.run in source.prior_runs:
            continue
        blockers.append(earlier)
    block_on_latest(blockers)
    return declaration


def active_history(history):
    # A finished recovery belongs to the original attempt. Keep its own row
    # addressable for the rerun check without counting the verdict twice.
    return (entry for entry in history.values()
            if entry.result != "void" and not (entry.recovery_attempt and entry.result is not None))


def authorize(entry, records, declarations, source_attempt=0, *, audit_void=False, later_history=None):
    history = effective_history(records)
    prior_attempts = retry(entry, history, later_history)
    if entry.key in history:
        raise ValueError(f"{entry.label} already has a plan or record.")
    source = None
    recovery = False
    if entry.source_run:
        source = history.get((entry.source_run, source_attempt))
        if source is None:
            raise ValueError(f"No verified plan or retained public record for run {entry.source_run}.")
        if source.match[:2] != entry.match[:2] or entry.prior_runs != (*source.prior_runs, source.run):
            raise ValueError(f"Dispatch does not match the original revisions or lineage of {source.label}.")
        end = source.first + source.count
        if entry.replay:
            if entry.count != end - 1:
                raise ValueError(f"Replay must cover the full requested range of {source.label}.")
            recovery = source.match == entry.match and not any(
                earlier.run == source.run and earlier.result in RESULTS for earlier in history.values()
            )
        elif (source.replay or source.test != entry.test or source.syzygy != entry.syzygy
              or source.result != OPEN or entry.first != end):
            raise ValueError(f"Continue {source.label} with the same test and Syzygy setting, "
                             "immediately following its range, and only after no verdict yet.")
    recovering = set()
    if recovery:
        links = earlier_recoveries(source)
        recovered_runs = {run for run, _, _ in links}
        block_on_latest(earlier for earlier in history.values()
                        if earlier.run in recovered_runs and earlier.result in RESULTS)
        if source.replay:
            # Check the original request before letting this recovery count as its result.
            # A result from a later run cannot qualify an earlier replay retroactively.
            original = {key: earlier for key, earlier in records.items()
                        if (int(earlier.run), earlier.attempt) < (int(source.run), source.attempt)}
            audit_entry(replace(source, result=None), original, declarations, later_history=history)
        recovering = {(run, attempt) for run, attempt, _ in links}
        recovering.add(source.key)
    declaration = match_qualification(entry, declarations, source, history, recovering)
    if entry.replay and not recovery and not declaration:
        raise ValueError(f"Replay of run {entry.source_run} requires a declared qualification; "
                         "only same-test, same-view recovery of a missing record is available.")
    blockers = []
    lineage = set(entry.prior_runs)
    for earlier in active_history(history):
        if earlier.pair != entry.pair:
            continue
        if earlier.key in recovering:
            continue
        if source and (not entry.replay or recovery):
            if earlier.run == source.run and earlier.key != source.key:
                blockers.append(earlier)
            elif (earlier.run not in lineage and lineage.intersection(earlier.prior_runs)
                  and (not earlier.replay or earlier.qualification == entry.qualification)):
                blockers.append(earlier)
            elif earlier.run not in lineage and (
                earlier.result in VERDICTS or earlier.result is None
                or earlier.result == OPEN and not earlier.qualification and not declaration
            ) and (not declaration or earlier.qualification == declaration["id"]):
                blockers.append(earlier)
        elif not declaration and not audit_void:
            blockers.append(earlier)
    block_on_latest(blockers)
    updated = replace(entry, qualification=declaration["id"] if declaration else "",
                      recovery_attempt=source.attempt if recovery else 0,
                      recovery_source_replay=bool(recovery and source.replay),
                      recovery_chain=earlier_recoveries(source) if recovery else (),
                      syzygy=source.syzygy if entry.replay else entry.syzygy)
    for earlier in prior_attempts:
        if updated.request != earlier.request:
            raise ValueError(f"{entry.label} changed the request of {earlier.label}.")
    return declaration, updated.recovery_attempt


def audit(contents, header, declarations, server, repository):
    prefix = contents[:HISTORICAL_BYTES]
    if sha256(prefix).hexdigest() != HISTORICAL_SHA256:
        raise ValueError("The original SPRT record prefix through run 46013930062 changed.")
    history = {}
    for row in tsv_rows(prefix.decode(), header):
        entry = from_record(row, server, repository)
        history[entry.key] = entry
    for row in tsv_rows(header_line(header) + contents[HISTORICAL_BYTES:].decode(), header):
        entry = from_record(row, server, repository)
        try:
            audit_entry(entry, history.copy(), declarations)
        except ValueError as error:
            raise ValueError(f"SPRT audit rejected {entry.label}: {error}") from error
        history[entry.key] = entry


def header_line(header):
    return "\t".join(header) + "\n"


def audit_source(entry, history, declarations):
    if not entry.source_run:
        return None
    sources = effective_history(history)
    if not entry.recovery_attempt:
        return source_entry(sources, entry.source_run)
    key = entry.source_run, entry.recovery_attempt
    if key not in sources:
        # A recovery can be the first committed row for its source. Check
        # each original request in the recorded lineage before using it.
        source = missing_source(entry, sources)
        if not source.replay:
            audit_entry(source, history, declarations)
        history[source.key] = source
        return source
    return sources[key]


def audit_entry(entry, evidence, declarations, *, later_history=None):
    source = audit_source(entry, evidence, declarations)
    source_attempt = source.attempt if source else 0
    if entry.replay and source and source.syzygy != entry.syzygy:
        raise ValueError(f"Replay changed the Syzygy setting of run {entry.source_run}.")
    declaration, recovery = authorize(entry, evidence, declarations, source_attempt,
                                      audit_void=entry.result == "void", later_history=later_history)
    decision = declaration["decision"] if declaration else ""
    if (entry.qualification != (declaration["id"] if declaration else "")
            or entry.decision != decision or entry.recovery_attempt != recovery
            or entry.recovery_source_replay != bool(recovery and source.replay)
            or entry.recovery_chain != (earlier_recoveries(source) if recovery else ())):
        raise ValueError("Qualification or recovery details do not match the recorded history.")
