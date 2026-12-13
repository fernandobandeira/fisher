# Draft nightly mutation schedule and upload handoff

The [inactive template](nightly-mutation-shadow.yml) describes one scheduled
workflow with a constant concurrency group, running cancellation disabled and
three UTC occurrences at 01:23, 03:41 and 05:29. Admission, each of the 16 fresh
60-minute parts and evidence reconciliation have distinct shadow job names.
Matrix siblings run independently. Each part checks the current attempt
before checkout and verifies both HEAD and its tree before execution. The
independent evidence job can run when a part fails or is skipped. An
independent calendar observer can read live evidence while siblings are queued
or when the final job never runs.

## Admission

`scripts/nightly_mutation_schedule.py` models the authority on one machine.
`initialize(path, first_night, workflow)` creates a SQLite journal in an
owner-only directory. Keep one journal across every fixture invocation.
`Workflow` identifies the repository by numeric ID and full name and the
reviewed workflow by numeric ID, proposed active path and exact workflow
file SHA-256. A `Run` adds the provider run ID, attempt number, event type,
cron and event revision. Authenticate those values independently of job
outputs. The cron selects a clock only. The authority supplies an
`Occurrence(night, slot, run)` with immutable UTC date attribution. Two
identical delayed deliveries can have different intended dates. In the
absence of independent attribution, leave the slot unanswered.

`admit(path, current, acquire)` calls `acquire()` inside a SQLite write
transaction. A hosted caller must also already be inside the single
workflow group. The callback returns a trusted `Snapshot` with these fields.

| Field | Source |
|---|---|
| `now` | Whole-second UTC instant of the reconciled observation |
| `occurrence` | Authoritatively attributed date, slot and exact run attempt, or null |
| `main_revision`, `main_tree` | Fresh authenticated tip of main and its tree at that observation |
| `attempts` | Complete retained and current calendar attempt records, including verified terminal states and earlier inconclusive admissions |
| `clear` | True only after reconciling provider activity, reservations and retained findings with the retry and recovery authority |

Authenticate `now` independently before passing a snapshot to the authority.
Withhold any snapshot whose time cannot be authenticated. If the time is
trusted and reconciliation, main or attempt data are unusable, pass
`clear=False`. Use a null occurrence when attribution is unavailable.
The journal records the latest in-scope observation time on a hold and
writes no admission receipt. An older snapshot stays stale across process
handoff, even if it would have qualified before the hold. A snapshot with
`clear=True` must supply usable data for the admission and reconciliation
checks. Validation errors roll back that transaction.

An unadmitted reader may appear in `attempts` with no selection, first
execution, result or terminal state. Admission excludes only this exact
candidate from the live-work check. An unrelated queued or active attempt
holds admission. Include every committed admission in subsequent
reconciliation, even if it returned no selection, all jobs were cancelled or
an acquisition failed. For a drift receipt, report a null selection and null
result. For a selected receipt, the calendar selection must match the
original pin. The caller must also account for pending contenders. Exclude a
pending workflow that the provider independently establishes cannot run or
report ahead of the current group holder and has no outstanding admission
or reservation. A queued job of an admitted run cannot be excluded this way.

The fixture allows a slot from its due time until the next scheduled slot,
including after midnight for the last slot. Expired deliveries and attempts
other than 1 have zero parts. Once a candidate is otherwise eligible, a
different current main produces a committed receipt with status `unknown`,
reason `main-drift` and zero parts. The current slot remains used and the next slot can start after
reconciliation verifies the earlier attempt has ended. Matching main
produces a committed selection. A serialized duplicate cannot write a new
receipt for the same night and slot or the same run ID. A missing observation
of an earlier receipt withholds a later admission. An absent journal is an
error. No admission means no permission to start.

Every part and the evidence consumer must independently authenticate the
current attempt and read the committed receipt using
`read_admission(path, current)`, or use the equivalent trusted binding in
`check_consumer(current, admission)`. Cached job outputs are routing hints.
The selected revision and tree are the only allowed checkout. A later tip
change does not change them. Rerunning only the evidence job fails the same
attempt check as rerunning a part or the whole workflow.

`observe(first_night, now, attempts)` runs the landed calendar independently
of admission and the provider delivery stream. At 02:53 an absent first
attempt is unknown. At a later observation a night with every trigger
missing still has an unknown result and the original three slot records.
The caller uses the retry and recovery contracts to extend these facts into
decisions and retain incidents. Any external reservation or unresolved
submission that could occupy the group must withhold admission.

## Evidence

`scripts/nightly_mutation_shadow.py` provides
`verify_parts(current, admission, plan_path, source, output, expected_plan=..., bounds=...)`.
The caller authenticates the current identity, committed admission, exact
plan, complete original pages, job-ID logs and artifact-ID ZIP downloads
using the [live verifier contract](nightly-mutation-live-draft.md). Use a new
output directory and keep the original input bytes immutable. Pin the
reviewed checkout and upload actions and the GitHub Actions jobs API step
numbers in `expected_plan`. The runner reports `Set up job` at step 1.
The template adds admission before checkout and verifies the pinned checkout
before running its scripts. Checkout, mutation execution, watchdog copy and
upload are API steps 3, 7, 8 and 9. The plan uses the `Shadow nightly part N`
job names with independently observed job IDs.
All 16 jobs must be present, including queued ones. The event SHA has
already matched the fresh selected SHA at admission, so the attempt and
job API head SHA must agree with the checkout. The selected tree belongs
to that commit and the part job verifies it before executing.

The independently trusted caller supplies `bounds["first_execution_at"]`
from the earliest verified start of code from the selected checkout across
the attempt. In this template, the first such command in each part is
`scripts/install-rust-toolchain` at API step 5. A part that starts this
script and fails before uploading still contributes its start time. The
step 7 mutation start binds the report to its part. A finalized upload can
support that binding while leaving earlier execution in other parts
unobserved. Before accepting a pass, the caller must establish the actual
first execution independently, including parts without verified reports,
and the [calendar](nightly-mutation-calendar-draft.md) requires selection to
be strictly earlier. An independently confirmed failure remains a failure
at that boundary.

The physical upload name is `nightly-mutation-R-A-part-N` for run R,
attempt A and zero-based part N. The upload action disables overwrite.
The verifier reuses the landed parsers on each original log and artifact
record. It checks successful steps, exact checkout and shard, upload
step bounds, finalized name, ID, digest and size, and the exact ZIP bytes
downloaded for that ID. An ambiguous ID or physical name cannot supply an
outcome. Each valid ZIP goes through existing safe extraction and watchdog
validation before its local directory is named `mutation-part-N`.
The handoff records the physical name, job ID, log SHA-256, finalized
artifact ID, digest and size, and report file hashes. Retain the authenticated
raw sources and their external pins alongside this handoff. A rejected part
leaves verified siblings available.

Call `classify(..., run_result=...)` with the same inputs to verify the attempt
afresh before classifying it. The invocation adapter receives the exact
attempt options and selected tree and returns original stdout, stderr and
process exit from the [landed result helper](nightly-mutation-result-draft.md).
It must run the helper on the pinned checkout with a fresh unsplit inventory.
The classification checks that the reports and attestation survive the
invocation unchanged. It retains stdout and stderr and writes `verdict.json`
last with the stdout digest and helper exit. A verified failure can count
during an active attempt. The workflow's
evidence job necessarily runs before the workflow ends. A separate trusted
observer verifies successful terminal state before it can accept a pass.
An inconclusive read is unknown and retains its diagnostics. Use the
existing recovery contract to retain confirmed failures across subsequent
inconclusive or terminal reads.

## Before activation

The template exits with unknown if installed without adapters. Hosted use
requires immutable occurrence attribution, an exact reviewed workflow identity,
trusted time, authenticated main and attempt reads, independent first execution
evidence and one durable authority shared by all contenders and observers.
A provider concurrency group can replace pending deliveries.
The fixture SQLite transaction protects
cooperating local processes and cannot fence another runner or resolve an
uncertain provider submission. Verify the shared authority and independent
observer, including total trigger loss, delayed occurrence and pending
replacement, before relying on the trials.

The acquisition draft currently calls the landed live verifier internally.
That entry point expects `mutation-part-N` in original upload logs and
provider metadata. Integrate authenticated raw acquisition with the shadow
adapter through a reviewed interface. Keep both the original provider
metadata and logs physically named. Only the verified extracted directories
use canonical names. Fixture replay is independent of unmerged acquisition,
retry and recovery scripts. Hosted authentication, shared durable retention,
notification delivery, launch authority and activation remain open.

Run the standalone controls with
`python3 -IB scripts/test-nightly-mutation-shadow.py`.
