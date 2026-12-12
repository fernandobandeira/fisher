# Draft verification during a nightly mutation attempt

Load `scripts/nightly-mutation-live` as a Python module and call
`verify_parts(plan_path, source, output, expected_plan=plan, bounds=bounds)`.
Pass paths for the raw plan, source directory and new output directory. Use
the plan and source layouts in the [provenance draft](nightly-mutation-provenance-draft.md).
The caller supplies the independently verified plan, including the selected
tree and every job ID in the 16-part workflow. The caller authenticates the
endpoint and file bytes, verifies pagination and keeps them immutable.

Pass these independent whole-second UTC observations in `bounds`.

| Field | Value |
|---|---|
| `selected_at` | Time the exact SHA and tree were selected on main |
| `attempt_started_at` | Verified start of this run attempt |
| `first_execution_at` | Verified first execution of the selected checkout, or null before any execution is verified |
| `acquired_at` | Authenticated acquisition time for this read |
| `attempt_ended_at` | Independently verified end or null while active |
| `attempt_conclusion` | Independently verified conclusion or null while active |

The job listing includes queued jobs. The verifier uses the attempt start
through acquisition while the attempt is live. A verified attempt end
provides a tighter bound for a terminal read. It uses the pinned provenance
checks for successful job steps, checkout, execution, upload and ZIP bytes.
Each accepted report must preserve its exact extracted path and file hashes.
An empty `memory-kills.log` records zero kills. Unrelated diagnostic text
is left unattributed. A missing log makes the part incomplete. A recognized
kill message with a missing, empty or malformed payload rejects its part
before the guard reads the reports. These evidence gaps leave independently
verified sibling findings available.

Consume the new output only after successful return. It contains
`evidence.json`, `reports/mutation-part-N/` and `attestation.json`. The
result helper can evaluate those reports using a fresh unsplit inventory
from the selected checkout. The caller must bind its stdout bytes, their
original capture digest and the process exit to the attestation. Accept a
passing verdict only with a separately verified successful end.

Run the standalone verification fixtures with
`python3 -IB scripts/test-nightly-mutation-live.py`.
