# Draft nightly mutation result contract

The offline helper evaluates one selected commit and one run attempt. It is a fixture and review entry point for fisher-g77g.1. Later automation owns selection time, GitHub lookups and downloads, notification, retry, and the stop and recovery rules in fisher-g77g.

## Inputs

Run the helper from the implementation checkout and give it the path to a clean, trusted checkout of the selected revision. The helper checks that checkout's HEAD and tree and uses its own mutation guard, Cargo configuration and registry of reviewed equivalents. Keep the checkout, extracted artifacts and attestation immutable until the helper exits. Keep the Cargo cache populated for the pinned tools and proof checks. Cargo runs offline under Fisher's existing heavy-check lock.

```sh
scripts/nightly-mutation-result \
    --revision a19dbe11b4f0bf35743c0f90c740a9eb2aa6c315 --run-id 1234 --run-attempt 2 \
    --checkout selected-checkout --artifacts extracted-parts --attempt verified-attempt.json
```

The trusted caller writes the attestation after verifying the repository, workflow, pinned full-scope checkout, run ID and attempt, the expected part matrix, and each named part's successful guard execution and upload. The caller also binds each extracted directory to that exact upload. The expected part count comes from the workflow's planned matrix, and each number in `verified_parts` denotes a successful execution and upload. The on-disk files alone cannot authenticate any of those facts. Keep attempt records and artifacts separate across retries, even for identical revisions.

```json
{
  "revision": "a19dbe11b4f0bf35743c0f90c740a9eb2aa6c315",
  "run_id": 1234,
  "run_attempt": 2,
  "part_count": 16,
  "verified_parts": [0, 3, 7]
}
```

Place each verified upload's contents in a directory named `mutation-part-N` under the artifact root. Keep the watchdog log, outcome and planned-mutant JSON, scenario logs and diffs. A verified part must be present exactly once, match its round-robin slice of a fresh unsplit inventory by exact mutant records and diffs, and pass the original guard's outcome validation. A failed or cancelled unrelated job can leave valid evidence in another part.

## Result

Standard output contains one JSON object with `revision`, `tree`, `run_id`, `run_attempt`, `status`, `verified_parts`, and `reasons`. `tree` is the verified source checkout tree, or null if checkout identity could not be established. `verified_parts` lists the parts the helper accepted. Before using a verdict, require one valid result object with the expected revision, run and attempt, and a status that matches the process exit code in the table below. Treat a crash, missing or malformed output, unsupported status or mismatched exit code as unknown. A confirmed failure requires both valid `failed` output and exit code 1. Retain the output, original artifacts and standard error for the audit trail. Standard error contains the original full reconciliation and watchdog diagnostics when available.

| Status | Exit | Evidence |
|---|---|---|
| `passed` | 0 | Every expected part is trusted and present, the original full merge matches the entire unsplit inventory exactly once, and the original full reconciliation accepts the outcomes and all reviewed proofs. |
| `failed` | 1 | The guard confirms a violation. Examples include a verified surviving mutant without review, a verified individual mutant timeout, a reviewed mutant verified to be caught, a stale proof for an observed reviewed mutant, and a reviewed site shared by distinct verified mutants when at least one survived. Confirmed failures survive missing or malformed sibling evidence. A reviewed site collision is observable without proof tooling. |
| `unknown` | 2 | No violation is confirmed and evidence is insufficient for full verification. Examples include missing or failed uploads, a mismatched revision or attempt, a part job timing out without validated outcomes, malformed evidence, and unavailable proof tooling. An unobserved reviewed site is left for full reconciliation. |

Run the standalone fixtures with `python3 scripts/test-nightly-mutation-result.py`. They reuse the guard's report validation and reconciliation with synthetic reports. The helper and fixtures have no caller in the current checks.
