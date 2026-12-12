# Nightly mutation calendar draft

`scripts/nightly-mutation-calendar` describes one observation of the nightly
mutation sample. The caller supplies the calendar, the time of the observation
and the attempt records. The report has no authority over work or landing.
Missing records describe this input alone. The durable record of failures and
repair verification belongs to fisher-g77g.2 and fisher-g77g.3.

The owner chose a full sample of the newest `main` at selection time (Q6) and
moved nightly mutation off the merge path (Q9). Under Q8, an inconclusive night
remains unknown while ordinary work and landing continue under the remaining
checks. The live system will notify the owner and retry an unknown outcome.
A confirmed failure alone calls for stopping work under that policy. This
script is an inactive reporter.

## Input and exit status

Supply one UTF-8 JSON object on standard input. A report is one JSON object on
standard output with exit status 0. Invalid input produces an error on standard
error, empty standard output and exit status 2.

| Key | Value |
|---|---|
| `now` | UTC observation instant |
| `policy` | Object with `first_night` (date), `selection_time` (UTC `HH:MM`), `deadline_minutes` (positive integer) and `retry_offsets_minutes` (possibly empty array of strictly increasing positive integers) |
| `attempts` | Array of attempt records as defined below. Each pair of `run_id` and `run_attempt` is unique. |

An attempt record has exactly these keys.

| Key | Value |
|---|---|
| `run_id`, `run_attempt` | Positive integers |
| `night` | Date or null |
| `slot` | Integer or null. Slot 0 is the first start. Slot 1 and up are retries. |
| `selection` | Null or an object with `revision` and `tree` strings, positive integers `run_id` and `run_attempt`, UTC instant `at`, and boolean `main_tip_verified` |
| `first_execution_at` | UTC instant or null. This is the first execution of code from the selected checkout. |
| `ended` | Boolean. True means the caller verified that the attempt can no longer run or report. |
| `result` | Null or an object with `status` (`passed`, `failed` or `unknown`), `revision` and `tree` strings, and positive integers `run_id` and `run_attempt` |

Dates are `YYYY-MM-DD` and instants are `YYYY-MM-DDTHH:MM:SSZ`. Missing,
extra or duplicate keys, invalid dates and times, wrong types and duplicate
attempt identities are invalid. Every configured slot and deadline for the
expected nights must fit the four-digit year range. Before the first night is
due, the same range check applies to that first configured night. Expected
slot and deadline instants may be later than `now`. A selection or first
execution later than `now` is echoed with a reason on its own attempt entry.

The caller verifies that `main_tip_verified` means the named revision and tree
were the tip of `main` at `selection.at` for that exact run and attempt.
Reachability from `main` or a claim from the run itself does not establish this.
The caller supplies a fisher-g77g.1 result from trusted evidence of that run
and attempt. A failure verified on partial evidence can arrive with `ended`
false. Every revision and tree is compared as a string.

## Calendar and evidence

Each night starts at its date and `selection_time` in UTC. Compute retry due
instants and the deadline by adding minutes to the first due instant. List
every night starting at `first_night` whose first slot is already due. The
date label stays with a retry or selection that crosses midnight.

An attempt is attributed when its night is in that list and its slot exists
for the night. A selection is trusted when it is at or before `now`,
`main_tip_verified` is true, and the selection's run ID and attempt match the
record. A result matches when its run ID, attempt, revision and tree match
that trusted selection.

- A **confirmed failure** is a trusted selection with a matching `failed`
  result. It can be reported from any slot, from an unattributed attempt or
  before an attempt ends. First execution is irrelevant to a confirmed failure,
  including when its supplied instant is later than `now`.
- A **full pass** is an attributed attempt with a trusted selection, a
  matching `passed` result and `ended` true. The selection must be at or
  after the slot's due instant and strictly before first execution. First
  execution must be at or before `now`.

## Report keys

| Key | Value |
|---|---|
| `observed_at` | The supplied `now` |
| `nights` | Every expected night in date order |
| `attempts` | Every attributed attempt entry |
| `unattributed` | Every unattributed attempt entry |
| `failures` | Every attempt entry with a confirmed failure |
| `unconfirmed` | Every attempt entry whose result says `passed` or `failed` and establishes neither a full pass nor a confirmed failure |
| `live` | Every attempt entry with `ended` false |

Attempt lists sort by reported night, slot, run ID and run attempt. Null
night and slot values sort last at their respective positions.

### Night and slot entries

A night entry has `night` (date), `deadline` (instant), `slots` (array),
`status`, `reasons` (array of strings) and `passes` (array). Each slot has
`slot` (integer), `due` (instant), `status` and `records` (array of objects
with `run_id` and `run_attempt`). Slots appear in slot order. A slot is
`recorded` if any record names it, even before it is due. Otherwise it is
`not-due` before its due instant and `no-record` from that instant. An array
with multiple records shows that the slot was named more than once.

A night is `failed` if any attributed attempt has a confirmed failure, and
otherwise `passed` if any attempt has a full pass. Without either it is
`pending` before its deadline or `unknown` from its deadline. An unattributed
failure still appears in `failures`.

The `passes` array lists every full pass for that night with its `run_id`,
`run_attempt`, `revision` and `tree`, including when the night's status is
`failed`. A night with no conclusive evidence lists the distinct reasons from
its attempt entries in alphabetical order, or `no-record` if it has no
records. The reasons array is empty for a passed or failed night.

### Attempt entries

| Key | Value |
|---|---|
| `record` | The complete supplied record, including its own selection |
| `attribution_reason` | Null when attributed. Otherwise the first reason that applies in this order: `no-night`, `no-slot`, `night-before-first`, `night-not-due`, `slot-out-of-range`. |
| `confirmed_failure` | Boolean |
| `full_pass` | Boolean |
| `reasons` | The evidence reasons below for a record that establishes neither a confirmed failure nor a full pass. A confirmed failure carries `first-execution-after-observation` when it applies. Empty if none apply. |
| `selection_delay_seconds` | Signed seconds from the attributed slot's due instant to selection. Null if attribution or selection is missing. |
| `latest_due_slot` | Null if selection is missing or no slot was due by the selection instant. Otherwise an object with `night`, `slot` and `due` for the latest such slot across all nights. When due instants tie, the later night and then the higher slot win the tie. A selection later than `now` uses its reported instant for this calculation and adds no nights to the observation. |

Evidence reasons are listed in the order below. A record can have several.

| Reason | Fact |
|---|---|
| `no-selection` | Selection is null |
| `tip-not-verified` | Selection is present with `main_tip_verified` false |
| `selection-other-attempt` | Selection's run ID or attempt differs from the record |
| `selection-after-observation` | Selection is later than `now` |
| `no-result` | Result is null |
| `result-other-attempt` | Result's run ID or attempt differs from the record |
| `result-other-revision` | Both result and selection are present and their revisions or trees differ |
| `result-unknown` | Result has status `unknown` |
| `not-ended` | `ended` is false |
| `selection-before-due` | A selection for an attributed slot predates that slot's due instant |
| `first-execution-after-observation` | First execution is later than `now` |
| `no-first-execution` | First execution is null |
| `selection-not-before-execution` | Both instants are present and selection is equal to or later than first execution |

A selection after a later due instant and two records for one slot remain
visible alongside any passes. A fresh selection of the same revision keeps
its own instant. The live system still needs to settle how it handles late or
duplicate starts, obtain trusted selections and partial results, and retain
each observation.

Run the standalone checks with
`python3 -IB scripts/test-nightly-mutation-calendar.py`. They use seed
`0xC41E2D` and compare only dates, slots and deadlines with the independently
authored `scripts/nightly_calendar_reference.py`.
