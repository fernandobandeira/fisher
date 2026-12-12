# Draft nightly mutation result contract

The offline helper evaluates one selected commit and one run attempt. It provides the local verdict from fisher-g77g.1 and the evidence validation for fisher-g77g.2. Later automation owns selection time, GitHub lookups and downloads, notification, retry, and the stop and recovery rules in fisher-g77g.

## Inputs

Run the helper from the implementation checkout and give it the path to a clean, trusted checkout of the selected revision. The helper checks that checkout's HEAD and tree and uses its own mutation guard, Cargo configuration and registry of reviewed equivalents. Keep the checkout, extracted artifacts and attestation immutable until the helper exits. Keep the Cargo cache populated for the pinned tools and proof checks. Cargo runs offline under Fisher's existing heavy-check lock.

```sh
scripts/nightly-mutation-result \
    --revision a19dbe11b4f0bf35743c0f90c740a9eb2aa6c315 --run-id 1234 --run-attempt 2 \
    --checkout selected-checkout --artifacts extracted-parts --attempt verified-attempt.json
```

The trusted caller writes the attestation after independently verifying the repository, workflow, pinned full-scope checkout, run ID and attempt, the expected part matrix, and each named part's successful guard execution and upload. The caller also binds each extracted directory to that exact upload and obtains the expected tree from the pinned commit. The expected part count comes from the workflow's planned matrix, and each number in `verified_parts` denotes a successful execution and upload. The on-disk files alone cannot authenticate any of those facts. Keep attempt records and artifacts separate across retries, even for identical revisions.

```json
{
  "revision": "a19dbe11b4f0bf35743c0f90c740a9eb2aa6c315",
  "run_id": 1234,
  "run_attempt": 2,
  "part_count": 16,
  "verified_parts": [0, 3, 7]
}
```

Emit each JSON key once, at every depth. The helper reads the raw attestation and rejects repeated keys even when the values agree. Non-finite numbers are also invalid, including exponent overflow. A rejected attestation supplies no verified parts for that evaluation. Repeating a part number inside an otherwise valid `verified_parts` array invalidates that part.

Place each verified upload's contents in a directory named `mutation-part-N` under the artifact root. Keep the watchdog log, outcome and planned-mutant JSON, scenario logs and diffs. A verified part must be present exactly once, match its round-robin slice of a fresh unsplit inventory by exact mutant records and diffs, and pass the original guard's outcome validation. Before reconciliation, the helper rejects duplicate keys and non-finite numbers in the two JSON documents, in Cargo JSON objects in scenario logs, and in the JSON payloads of watchdog records. Ordinary text in the logs follows the original guard's handling. A rejected upload invalidates every outcome from that part. A failed or cancelled unrelated job can leave valid evidence in another part.

## Result

Standard output contains one JSON object with `revision`, `tree`, `run_id`, `run_attempt`, `status`, `verified_parts`, and `reasons`. `tree` is the verified source checkout tree, or null if checkout identity could not be established. `verified_parts` lists the parts the helper accepted.

The offline caller can load `scripts/nightly-mutation-result` as a Python module and call `validate_result(options, expected_tree, stdout, returncode)`. Supply the expected revision, run, attempt and trusted attestation path in `options`, the independently obtained tree, and the raw stdout and exact exit code from the helper process. The validator checks the attempt tuple, tree, and exit code against the table below. Each part in the result must occur exactly once in the matching attestation. A pass requires the entire matrix and a failure requires at least one verified part. A crash, missing output, duplicate key, non-finite number or other invalid result yields `unknown` with no verified parts. Feed raw stdout to the validator before decoding it elsewhere.

Retain the raw result, original artifacts and standard error for the audit trail. Standard error contains the original full reconciliation and watchdog diagnostics when available. Keep independently verified failure evidence if a separate copy of the attestation, result or another part is rejected.

| Status | Exit | Evidence |
|---|---|---|
| `passed` | 0 | Every expected part is trusted and present, the original full merge matches the entire unsplit inventory exactly once, and the original full reconciliation accepts the outcomes and all reviewed proofs. |
| `failed` | 1 | The guard confirms a violation. Examples include a verified surviving mutant without review, a verified individual mutant timeout, a reviewed mutant verified to be caught, a stale proof for an observed reviewed mutant, and a reviewed site shared by distinct verified mutants when at least one survived. Confirmed failures survive missing or malformed sibling evidence. A reviewed site collision is observable without proof tooling. |
| `unknown` | 2 | No violation is confirmed and evidence is insufficient for full verification. Examples include missing or failed uploads, a mismatched revision or attempt, a part job timing out without validated outcomes, malformed evidence, and unavailable proof tooling. An unobserved reviewed site is left for full reconciliation. |

Run the standalone fixtures with `python3 scripts/test-nightly-mutation-result.py`. They reuse the guard's report validation and reconciliation with synthetic reports. The helper and fixtures have no caller in the current checks.
