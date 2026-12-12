# Draft nightly mutation provenance contract

`scripts/nightly-mutation-provenance PLAN.json SOURCE NEW_OUTPUT` is an offline entry point for one selected, completed mutation attempt. It produces the attestation consumed by [the nightly mutation result helper](nightly-mutation-result-draft.md) and the extracted reports for that attestation. Provenance covers execution and upload. The result helper evaluates report contents and the mutation verdict.

## Trusted selection and plan

The caller pins the repository, workflow ID and path, actual triggering event, branch, selected checkout revision, run ID and attempt. Independently establish the complete part matrix and its part-to-job-ID bindings before verifying uploads. Job IDs are assigned for each run attempt. The workflow inspection must establish how its matrix and trusted execution records bind those IDs to shards. Job names and artifact names alone cannot establish that binding.

Use this plan shape, with one entry for every part from zero through `part_count - 1`.

```json
{
  "repository": "example/fisher",
  "repository_id": 310,
  "head_branch": "main",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "run_id": 410,
  "run_attempt": 1,
  "event": "push",
  "workflow_id": 210,
  "workflow_path": ".github/workflows/check.yml",
  "part_count": 1,
  "checkout_action": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  "upload_action": "cccccccccccccccccccccccccccccccccccccccc",
  "step_numbers": {"checkout": 2, "execute": 5, "watchdog": 6, "upload": 7},
  "parts": [{"part": 0, "job_id": 1010, "job_name": "mutation-part (0)"}]
}
```

The draft verifier understands the inline commands and runner log layout of the Check workflow at `a19dbe11`. A trusted plan for it specifies `push` for the archived main push. A future nightly workflow needs a separately reviewed binding. The caller must verify that the selected revision supplies the expected workflow, pinned actions, step semantics and full-workspace plan. In particular, the workflow must run the pinned checkout and mutation sequence without bypasses, hidden failures, report reuse or alternate producers.

## Raw records

| Path under `SOURCE` | Caller obtains |
|---|---|
| `attempt.json` | GitHub's record for the selected run **attempt** |
| `jobs.json` | First page of jobs for that attempt |
| `artifacts.json` | First page of artifact metadata for that run |
| `jobs/ID.log` | Raw job log fetched by job ID |
| `artifacts/ID.zip` | Exact downloaded ZIP bytes fetched by artifact ID |

For a paginated response, place later pages alongside the first as `jobs.2.json`, `jobs.3.json`, and so on, or the corresponding `artifacts.N.json`. Each page retains its original JSON bytes and `total_count`. The caller authenticates the endpoint, repository, page order and completeness, and the IDs used to fetch files. Keep input files immutable for the invocation. Reformatting JSON through a parser can erase duplicate-key evidence.

The verifier requires a completed attempt. An in-progress attempt, including one with a queued sibling, is outside this draft's scope. The parent task needs to verify completed parts independently while the attempt is still running.

For a completed attempt, the verifier independently checks each planned job's identity, successful steps, timestamps, checkout, full execution command and scope, shard arguments, watchdog log inclusion and upload. It checks log order at the precision of the log timestamps and compares log lines against API windows at whole-second precision. Between the job name and cleanup, a second checkout, conflicting Git HEAD record, error, cancellation or conflicting scope record excludes the part, including between step windows. Required checkout, execution and upload records must occur in their respective steps.

The verifier binds the upload to the job log's single finalized receipt and checks that each artifact ID is claimed by only one verified job log. It then checks the artifact metadata's run, repository, revision, digest, size and download bytes. Historical artifact records have no attempt number. The verified job and its finalized upload establish that link. A replacement with a different ID cannot satisfy it.

## Output

Exit 0 writes `attestation.json` with the existing five fields, `evidence.json` with the selection and one record per planned part, and `reports/mutation-part-N/` for each verified part. It can succeed with zero verified parts. A failed or cancelled job, absent or ambiguous record, or invalid report ZIP excludes the affected part and records a reason. Parts claiming the same upload ID are all excluded. Other proven parts are retained, even after an unrelated cancellation. A malformed plan, mismatched attempt, malformed page envelope, incomplete page set or output failure exits 2. Consume output only after exit 0, and pass `--artifacts OUTPUT/reports --attempt OUTPUT/attestation.json` to the result helper.

The evidence includes the SHA-256 of each checked job log and records the finalized ZIP identity and digest when available. A part with an empty `reasons` list includes `report_files`, an exact map from archive-relative report paths to lowercase SHA-256 hashes. If moving or retaining an extracted report for later use, verify exact file membership and each digest against that part's record and preserve its attestation and selection. Reports are extracted into a new directory from the same ZIP bytes whose digest passed verification. The caller must keep the output immutable through result evaluation.

Extraction checks each member's local header, data descriptor when present, and byte range against the central directory. It verifies the complete stored or DEFLATE stream in bounded chunks and checks its uncompressed byte count and CRC. Each member record must end at the next local header or central directory. Member paths may have up to 128 components, each up to 255 bytes in the filesystem encoding. A ZIP member that exceeds a filesystem path limit during extraction is rejected with its part. I/O failures creating, writing, publishing or cleaning up output are fatal.

Run the standalone fixtures with `python3 -I scripts/test-nightly-mutation-provenance.py`.
