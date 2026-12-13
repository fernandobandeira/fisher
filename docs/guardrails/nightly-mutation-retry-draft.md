# Nightly mutation retry draft

This offline component takes one trusted observation on standard input and
reads its calendar through [nightly-mutation-calendar](../../scripts/nightly-mutation-calendar).
It proposes notices and can reserve one retry in an owner-only local SQLite
journal. The fixture uses the trial UTC calendar in fisher-g77g.2.

## Interface

Run `python3 -IB scripts/nightly-mutation-retry STATE.sqlite < observation.json`.
Place the journal in an existing owner-only directory, such as one made by
`mktemp -d`. The callable is `decide(observation, state_path)` and is also
available through `runpy.run_path("scripts/nightly-mutation-retry")["decide"]`.
The CLI returns one JSON object with exit 0 or a diagnostic on stderr with
exit 2. Integrators must treat an error as unavailable decision evidence.

The input is an object with three required keys and one optional key.

| Key | Contents |
|---|---|
| `calendar` | Unchanged calendar input with `now`, `policy` and `attempts`. Only the trusted caller may populate it. |
| `outstanding_incident_ids` | Required array of nonempty incident ID strings from the latest recovery reconciliation. An explicit empty array means recovery found zero outstanding incidents. Without failure bindings, duplicate IDs are harmless. |
| `reconciliation` | Null, or the independently authenticated snapshot described below. |
| `failure_bindings` | Optional recovery output bound to this calendar observation and the complete retained set of findings. |

The planned caller uses the recovery result only when it has `valid: true`
and includes an `outstanding_incident_ids` array. Recovery exits 2 with
`valid: false` and omits the list when evidence is unavailable. In that
case, or when the list is missing, the caller must hold retries and treat
the decision as unavailable. The retry helper rejects a missing or invalid
list before opening its journal.

Pass `failure_bindings` and `outstanding_incident_ids` unmodified from the
same validated recovery output for this read. The caller supplies recovery
with the complete findings established independently for every confirmed
attempt, including unattributed failures and additional findings from the
same attempt. Run-supplied flags cannot authorize resolution. The retry
helper checks the binding against the calendar and outstanding IDs. The
caller and recovery establish the completeness and provenance of the findings.

`failure_bindings` contains `observed_at`, exactly equal to `calendar.now`,
and `failures`, an array with one row for each bound failure. Each row has
`run_id` and `run_attempt` as positive integers, `revision` and `tree` as
strings matching the confirmed calendar result, `incident_ids` as a
nonempty array covering every finding for that attempt, and
`resolved_incident_ids` as the subset verified resolved. With bindings
present, all incident IDs use recovery's lowercase 64-hex format and are
unique within each array. An incident can belong to only one failure row.
Every unresolved ID in a row must be outstanding, and every resolved ID
must be absent from the outstanding list. A confirmed failure without a
binding remains open. An invalid or stale binding returns exit 2 before
opening the journal.

For retries, reconciliation must be a complete snapshot of work that can
occupy the shared nightly exclusion. Supply `acquired_at` equal to the
calendar's `now`, `complete` as true, `attempts` as an array of
`{run_id, run_attempt, ended}` records, and `reservations` as an array of
`{reservation_id, night, slot, run_id, run_attempt, used_at}` receipts.
`ended` covers continued execution or reporting. A queued attempt is live.
Exclude the reconciliation reader itself. The verified identities and
terminal states must match the calendar input exactly. A receipt binds a
nonempty reservation ID and a positive retry slot on a particular night to
one run and attempt. The caller verifies those bindings independently of
calendar slot guesses and the run's labels. Every receipt must independently
use exact integer types and the calendar's UTC format. Receipt time must
precede or equal all observed selection and first execution bounds, including
bounds retained when a later observation omits them. On a read at or after
the journal clock, first-use and journaled receipts must satisfy the
timing reported in the current calendar as well as retained timing.
Each reported time must fall between the receipt's use time and the
observation time, including either endpoint. This includes a selection
whose main tip is unverified or an execution time after the observation.
Journaled receipts are checked even when the caller omits them or
reconciliation is stale.

For a backward observation under the same policy, receipt revalidation
uses only retained timing and the journal clock. Verified selection and
in-range execution from that observation can add bounds, including for an
attempt the journal has never seen. A receipt contradiction holds retries
as `ambiguous-reservation` across restarts and nights. The journal keeps any
accepted receipt. Repeating a receipt that conflicts with a retained bound
preserves the hold. When a contradiction came from current timing that
was ineligible for retention, the caller must supply a fresh receipt
satisfying current and retained timing to clear the hold. A fresh valid
receipt can also resolve ambiguity from malformed input. A new receipt for
an attempt saved by an older helper without the execution field needs a
fresh observation of that bound.

## Decisions and journal

- `calendar` is the unmodified report for this observation. The
  `attempt_history` list retains each attributed attempt's slot, independently
  verified selection, earliest observed execution, terminal status and
  full-pass flag across observations. An attempt with conflicting verified
  selections keeps its earliest selection bound and is marked ambiguous.
  An attempt first seen in a backward observation has a `timing_only`
  marker until an observation at or after the journal clock supplies its
  attempt record. Its slot and lifecycle state stay unset until then.
  Conflicting verified selections hold retries as `ambiguous-attempt` even
  when both selections arrived in backward observations and later reads
  omit the attempt. Repeated identical timing evidence preserves eligibility
  for unrelated retries.
  A later pass belongs to its own selection. The retry journal stores these
  facts for deciding slot occupancy. The evidence and repair journals retain
  incident details and decide their resolution.
- `confirmed_stop` is true when the supplied current incident list is
  nonempty or this read contains a confirmed calendar failure without a
  binding that resolves every finding for that attempt. Omitting bindings
  preserves the stop for every confirmed calendar failure. Forward new
  verified failures to the incident journal before forgetting this read.
  An exact resolution leaves the calendar and historical failed night
  intact. It can let a later unknown night retry after fresh reconciliation
  if every other gate allows it. The landing boundary evaluates its own
  requirements independently.
- `unknown_nights` lists unresolved gaps from this read, taking retained full
  passes into account. `alerts` lists newly committed unknown-night proposals,
  once per date and starting at its deadline. `alert_history` exposes all
  proposals after a restart. The kind and night form a stable delivery key.
  The caller handles delivery and verifies receipt separately.
- `retry.status` is `none`, `held` with reasons, or `reserved` with
  `{night, slot, reserved_at, reservation_id}`. A fresh snapshot must
  reconcile all known live attempts, including ones that vanish from a
  subsequent read. Receipt reconciliation runs even while an attempt is
  live or a confirmed stop is present. Missing and null night labels are
  ambiguous. They hold retries until independently corrected using the same
  reservation ID on a fresh snapshot. An unidentifiable receipt holds retries
  for operator reconciliation.
- The fixture policy offers only a unique latest due slot globally. The next
  due slot ends that offer window, including a new night's first slot.
  Slot 0 belongs to the initial runner. Tied due instants hold rather than
  selecting a night. An unused retry is eligible only for an unknown night.
  The production policy for late starts is open. A pending reservation
  survives the end of its offer window and holds all future reservations
  until its verified consumption is recorded. A local reservation ID is
  returned only to the invocation that commits it.
- The SQLite version-1 journal serializes local decisions with
  `BEGIN IMMEDIATE`. All cooperating processes must share the same intact
  journal. Policy changes and backward observations hold. A different policy
  contributes no journal evidence. Backward observations under the same
  policy contribute timing and can invalidate an accepted receipt. They
  leave the journal clock, terminal states, alert proposals and receipt
  acceptance unchanged. A process lost
  after reserving but before any use leaves a pending reservation for
  operational reconciliation. Starting a run requires a local grant, shared
  exclusion with the original runner, and a fresh authenticated read inside
  that exclusion.

## Readback after interruption

`python3 -IB scripts/nightly-mutation-retry --alerts STATE.sqlite` prints a
JSON array of all committed alert proposal objects, including proposals the
caller may already have acknowledged. The caller can use it after a process
exits between committing a proposal and recording a delivery receipt.

`python3 -IB scripts/nightly-mutation-retry --pending STATE.sqlite` prints
a JSON array of committed local reservations that still lack a receipt.
Each object contains `night`, `slot`, `reservation_id` and `reserved_at`.
After a lost response, use the exact ID to reconcile any independently
verified use in a fresh observation. Readback grants no permission to
launch or relaunch. The reservation remains pending until the decision
command accepts its verified receipt.

Both commands only read a version-1 journal in rollback mode, in the same
owner-only local directory. They read no stdin, create no database or
sidecar, and record neither a grant nor a delivery. A valid initialized
journal with no matching entries yields `[]` and exit 0. A missing,
unreadable, corrupt or unsupported journal yields a diagnostic on stderr
and exit 2. The caller must preserve and reconcile the original journal.

## Example

At the deadline for a missing night, this proposes one notice and leaves
`confirmed_stop` false. The first retry is due at 03:41 UTC.

```sh
journal=$(mktemp -d)/retry.sqlite
python3 -IB scripts/nightly-mutation-retry "$journal" <<'JSON'
{
  "calendar": {
    "now": "2026-12-14T02:53:00Z",
    "policy": {
      "first_night": "2026-12-14", "selection_time": "01:23",
      "deadline_minutes": 90, "retry_offsets_minutes": [138, 246]
    },
    "attempts": []
  },
  "outstanding_incident_ids": [],
  "reconciliation": {
    "acquired_at": "2026-12-14T02:53:00Z", "complete": true, "attempts": [], "reservations": []
  }
}
JSON
```

At 03:41 UTC on a later night, the caller can pass this binding alongside
the current calendar and an empty outstanding list once recovery verifies
the repair for this exact confirmed attempt.

```json
{
  "observed_at": "2026-12-15T03:41:00Z",
  "failures": [{
    "run_id": 101,
    "run_attempt": 1,
    "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "tree": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    "incident_ids": ["cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"],
    "resolved_incident_ids": ["cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"]
  }]
}
```

## Local verification

The handoff test feeds five trusted observations through fresh processes.
It starts with a clean partial result, then supplies a confirmed live
failure, a cancellation with no available result, an unrelated pass on the
following night, and a fresh coordinator read carrying the retained
incident ID. The test starts at the calendar input. The integrated exercise
starts with authenticated partial evidence and continues through the calendar,
incident recovery after handoff, retries held, and repair verification.

```sh
python3 -IB scripts/test-nightly-mutation-retry.py
python3 -IB scripts/test-nightly-mutation-retry.py --controls
```
