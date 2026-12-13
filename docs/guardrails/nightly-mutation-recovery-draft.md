# Inactive nightly mutation recovery draft

`scripts/nightly-mutation-recovery check SNAPSHOT` replays confirmed failures and repairs, then evaluates one candidate targeting `main`. The helper uses offline fixtures. The current [landing rules](../process.md#coordinating-final-landing) remain in force.

## Trusted caller records

The caller owns the append-only history and supplies complete, immutable JSON snapshots. It verifies repository, workflow, source tree, run and attempt, and artifact provenance before supplying any findings or successful receipts. Keep the underlying evidence for each record. Use the [nightly mutation result verifier](nightly-mutation-result-draft.md) and the exact attempt and part evidence at this boundary. The caller also checks the actual pull request, review, required suites, dependencies and claim. It vouches for isolated fixes and samples the current main tip and applicable push Check independently of the nightly verdict.

Use draft `version: 1` with the fields below. Each field listed is required. Earlier private snapshots lack the required failure evidence, so replay requires fresh snapshots built from the original captures. Use lowercase, full 40-hex Git object IDs and positive integer run and attempt IDs. Every timestamp uses strict whole-second UTC (`YYYY-MM-DDTHH:MM:SSZ`, hours 00–23 and seconds 00–59). Unsupported versions, duplicate JSON keys and malformed records cause an invalid decision and hold. A consumer must check `valid` and the exit status before consuming the incident list or failure bindings.

| Snapshot field | Value |
|---|---|
| `history` | The ordered attempt, review and resolution records below. `at` is acquisition time. Exact repeated deliveries are idempotent. |
| `main` | `revision`, `tree` and `push_check` for the current tip. A run pointer has `run_id` and `run_attempt`. Use null if the latest applicable push Check cannot be obtained. |
| `candidate` | Null or `head`, `reviewed_head`, `base` (`"main"`), boolean `checks_passed` for existing landing checks, and `main_fix`. |
| `nightly_status` | Calendar or caller status (`passed`, `failed`, `unknown`). A missing night stays unknown. A failed summary requires at least one bound confirmed calendar failure. Existing verified resolutions can clear those incidents. The retry component owns notifications and retries. |
| `failure_evidence` | The calendar's `observed_at`, its complete `failures` as exact `run_id`, `run_attempt`, `revision`, `tree` identities, and `events` containing the complete independently retained mutation findings. Include unattributed entries from the calendar's failure list. |

Build `failure_evidence.events` from independently authenticated, immutable retained captures. Build it separately from `history`, which the helper verifies against those captures. Each event is a `nightly` or `full-mutation` attempt record with at least one verified finding. Include every retained sighting, including findings a later calendar read omits after cancellation, missing uploads or an unrelated pass. Each sighting must match the attempt and its timestamps, status, parts, violation and evidence reference in `history`. Each calendar failure must have a matching retained nightly finding. Retained full-mutation findings can hold work and landing through their own incidents. Exact duplicate deliveries are idempotent. Acquire the calendar at or after the newest history and retained observation in this snapshot. A bare failed summary, missing or altered sightings and unbound calendar identities make the decision invalid.

Every history record includes `kind`, `at`, `revision`, and `tree`.

| History kind | Additional fields and meaning |
|---|---|
| `nightly`, `full-mutation`, `push-check` | `run_id`, `run_attempt`, `status`, `created_at`, `started_at`, `completed_at`, `findings`. Use `pending` for queued or in-progress, `unknown` for inconclusive, or `passed`, `failed`, `cancelled` for terminal. Use null for a start or completion that has yet to occur. `full-mutation` identifies an independently verified fresh full-workspace recovery execution and reconciliation. |
| `review` | `repair_id` identifies the ticketed isolated repair and review outside this helper. `incident_ids` names previously observed incidents. The SHA and tree pin the repair. |
| `resolution` | `repair_id`, `mutation`, and `push_check`. Both receipts use run pointers. The SHA and tree are the independently read current tip when recording the resolution. The push pointer identifies the then-current push Check. |

Each verified finding has `parts` (sorted, unique, zero-based part numbers), `violation` (stable guard finding identity), and `evidence` (a reference to retained verified evidence). A workspace-level terminal failure may use an empty part list. Live findings can arrive with a pending attempt or inconclusive siblings. Push Check records have an empty findings list. The helper derives each incident ID from the attempt kind, revision, tree, run, attempt, parts and violation, and keeps distinct sightings. A later sighting of the same finding keeps the incident ID and resolution and adds the observation. A distinct later finding on the same attempt has its own incident and requires its own resolution.

A resolution covers only the incidents named before review, and the repair must change each failing SHA and tree. The successful runs have different run IDs and start after review. The exact attempts must already appear in the history at resolution, match its SHA and tree and have consistent evidence on replay. Later failure in a different push attempt affects the current push Check while keeping the earlier resolution. A pending or unknown read acquired at or after the terminal observation of the same attempt disqualifies that receipt and invalidates any dependent resolution. An earlier inconclusive read can settle when terminal evidence arrives. Exact redelivery retains its original acquisition time. After a conflict, record fresh qualifying receipts to resolve the incidents.

A `main_fix` entry is either null or a caller-verified isolated fix with `repair_id`, `incident_ids`, and `push_check`. It must name an outstanding incident if any are open and the exact current push attempt if it is failed. Use an empty list and null for inapplicable associations. It still needs matching reviewed and live heads and passing existing landing checks. Missing, pending, cancelled or unknown push Check holds landing. A missing nightly sample by itself leaves otherwise eligible work and landing available.

## Decisions and simulation

`check` exits 0 for a valid evaluation, including a hold. It returns `ordinary_work_allowed`, `landing` (`ordinary`, `main-fix` or `hold`), `outstanding_incident_ids`, `incidents`, `verified_resolutions`, `rejected_resolutions` and the current push and nightly statuses. `failure_bindings` includes the calendar's `observed_at` and one row in `failures` per confirmed calendar identity, ordered by run ID, attempt, revision and tree. Each row includes sorted `incident_ids` from every retained finding on that exact nightly attempt and sorted `resolved_incident_ids` credited by verified resolutions. The result is derived from the records on every invocation.

`scripts/nightly-mutation-recovery simulate INITIAL CURRENT` reads two separate snapshots. Retain the initial input and acquire the current one immediately before calling. Both are parsed, bound to the retained evidence and replayed again. Any input change or hold yields exit 1 and an empty submission. Exit 0 includes the pinned reviewed head and eligibility in `simulated_submission`. Invalid or unavailable evidence at either entry point yields exit 2 and a hold. Only valid decisions emit authoritative incident lists and failure bindings.

Run the fixture suite with `python3 -I -B scripts/test-nightly-mutation-recovery.py`. The live integrations for acquisition, history persistence, stack and claim reconciliation, and race handling are still open under fisher-g77g.3.
