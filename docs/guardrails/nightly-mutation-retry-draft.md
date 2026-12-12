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

The input is an object with these exact keys.

| Key | Contents |
|---|---|
| `calendar` | Unchanged calendar input with `now`, `policy` and `attempts`. Only the trusted caller may populate it. |
| `outstanding_incident_ids` | Required array of nonempty incident ID strings from the latest recovery reconciliation. An explicit empty array means recovery found zero outstanding incidents. Duplicate IDs are harmless. |
| `reconciliation` | Null, or the independently authenticated snapshot described below. |

The planned caller uses the recovery result only when it has `valid: true`
and includes an `outstanding_incident_ids` array. Recovery exits 2 with
`valid: false` and omits the list when evidence is unavailable. In that
case, or when the list is missing, the caller must hold retries and treat
the decision as unavailable. The retry helper rejects a missing or invalid
list before opening its journal.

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
calendar slot guesses and the run's labels. All instants use the calendar's
UTC format.

## Decisions and journal

- `calendar` is the unmodified report for this observation. The
  `attempt_history` list retains each attributed attempt's slot, independently
  verified selection, terminal status and full-pass flag across observations.
  A later pass belongs to its own selection. The retry journal stores these
  facts for deciding slot occupancy. The evidence and repair journals retain
  incident details and decide their resolution.
- `confirmed_stop` is true when this read contains a confirmed calendar
  failure or the supplied current incident list is nonempty. Forward new
  verified failures to the incident journal before forgetting this read.
  Once an incident is resolved, pass the current outstanding list and the
  current calendar observation. Replaying a historical failure as a current
  calendar observation can report a stop. The landing boundary evaluates its
  own requirements independently.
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
  reservation ID. An unidentifiable receipt holds retries for operator
  reconciliation.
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
  journal. Policy changes and backward observations hold. A process lost
  after reserving but before any use leaves a pending reservation for
  operational reconciliation. Starting a run requires a local grant, shared
  exclusion with the original runner, and a fresh authenticated read inside
  that exclusion.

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
