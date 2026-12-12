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

Place each verified upload's contents in a directory named `mutation-part-N` under the artifact root. Keep the watchdog log, outcome and planned-mutant JSON, scenario logs and diffs. A verified part must be present exactly once, match its round-robin slice of a fresh unsplit inventory by exact mutant records and diffs, and pass the original guard's outcome validation.

Before reconciliation, the helper rejects duplicate keys and non-finite numbers at every depth of the two JSON documents, watchdog JSON payloads and Cargo records selected by the guard's scenario log reads. It checks the entire log for `compiler-message` records when the outcome is `Unviable`. A watchdog kill that resolves to a mutant outcome selects its reported `log_path` and executable, regardless of file suffix or mutant outcome. For each selected executable, the guard reads through the first matching test artifact or to the end if there is no match. The helper checks `compiler-artifact` records within that lookup. A later record can still be evidence for another executable or for compile diagnostics. These checks inspect every top-level `reason` before normalization, including repeated or escaped spellings. The guard reads baseline logs and ordinary nextest outcomes as text. Every reported log and diff still has to be present inside its part.

A rejected upload invalidates every outcome from that part. An input that exceeds the watchdog selector's parser limit can leave watchdog attribution unavailable while the original outcome reader still verifies the part. Those outcomes can support a confirmed failure. If full reconciliation fails and there is no confirmed failure, the verdict is unknown.

## Result

Standard output contains one JSON object with `revision`, `tree`, `run_id`, `run_attempt`, `status`, `verified_parts`, and `reasons`. `tree` is the verified source checkout tree, or null if checkout identity could not be established. `verified_parts` lists the parts the helper accepted.

The trusted caller runs the helper and captures its stdout as bytes and its exit code directly from the subprocess. Compute the lowercase SHA-256 hex digest immediately from those captured bytes, before decoding or persistence. If validation happens later, keep the digest and exit code in a trusted record bound to that invocation and separate from the result artifact. A digest read from the artifact or computed from a retrieved copy cannot serve as the expected digest.

The offline caller can load `scripts/nightly-mutation-result` as a Python module and call `validate_result(options, expected_tree, stdout, returncode, expected_stdout_sha256=digest)`. Supply the expected revision, positive integer run and attempt IDs and trusted attestation as a `pathlib.Path` in `options`. Supply the independently obtained tree, original exit code, original capture digest and raw stdout bytes to validate. The validator compares the bytes to the trusted digest before decoding, then checks the attempt, tree and exit code. Each part in the result must occur exactly once in the matching attestation. A pass requires the entire matrix and a failure requires at least one verified part. A missing or mismatched digest, invalid options, process crash, duplicate key, non-finite number or other invalid result yields `unknown` with no verified parts. This comparison establishes byte integrity relative to the trusted capture. Authentication of the helper invocation, checkout, execution and uploads belongs to the caller.

Retain the raw result, original artifacts and standard error for the audit trail. Standard error contains the original full reconciliation and watchdog diagnostics when available. Keep independently verified failure evidence if a separate copy of the attestation, result or another part is rejected.

| Status | Exit | Evidence |
|---|---|---|
| `passed` | 0 | Every expected part is trusted and present, the original full merge matches the entire unsplit inventory exactly once, and the original full reconciliation accepts the outcomes and all reviewed proofs. |
| `failed` | 1 | The guard confirms a violation. Examples include a verified surviving mutant without review, a verified individual mutant timeout, a reviewed mutant verified to be caught, a stale proof for an observed reviewed mutant, and a reviewed site shared by distinct verified mutants when at least one survived. Confirmed failures survive missing or malformed sibling evidence. A reviewed site collision is observable without proof tooling. |
| `unknown` | 2 | No violation is confirmed and evidence is insufficient for full verification. Examples include missing or failed uploads, a mismatched revision or attempt, a part job timing out without validated outcomes, malformed evidence, and unavailable proof tooling. An unobserved reviewed site is left for full reconciliation. |

Run the standalone fixtures with `python3 scripts/test-nightly-mutation-result.py`. They reuse the guard's report validation and reconciliation with synthetic reports. The helper and fixtures have no caller in the current checks.
