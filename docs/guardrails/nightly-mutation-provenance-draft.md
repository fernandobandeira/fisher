# Draft nightly mutation provenance contract

`scripts/nightly-mutation-provenance PLAN.json SOURCE NEW_OUTPUT` is an offline entry point for one selected, completed mutation attempt. It produces the attestation consumed by [the nightly mutation result helper](nightly-mutation-result-draft.md) and the extracted reports for that attestation. The verifier checks the expected job, checkout, execution and upload records. The result helper evaluates report contents and the mutation verdict.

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

The draft verifier understands the inline commands and runner log layout of the Check workflow at `a19dbe11`. A trusted plan for it specifies `push` for the archived main push. A future nightly workflow needs a separately reviewed binding. The caller must verify that the selected revision supplies the expected workflow, pinned actions, step semantics and full-workspace plan. The caller must review the workflow, actions and shell code for bypasses, hidden failures, report reuse and alternate producers.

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

For a completed attempt, the verifier checks each planned job's identity, successful steps, timestamps, checkout records, full execution command and scope, shard arguments, watchdog log inclusion and upload. Required checkout, execution and upload records must occur in their respective steps. Between the job name and cleanup, an error, cancellation or conflicting scope record excludes the part, including between step windows.

The API timestamps used for these checks and every job log timestamp must use fixed-width ASCII UTC with valid Gregorian dates, hours 00–23, and minutes and seconds 00–59. API timestamps end in `Z` at whole-second precision. Log timestamps can include one to nine decimal digits before `Z`. The verifier orders log lines at their full precision and compares them with API windows using the log timestamps' whole seconds. An invalid attempt timestamp exits 2. An invalid job, step, artifact or log timestamp excludes its part.

In that same span, the verifier checks the visible Git records in the pinned log format after removing runner color codes. It recognizes lines starting, after optional indentation, with an unquoted `git` or a path ending in `/git`, including after `[command]` or `##[group]Run`. The single exact `[command]/usr/bin/git checkout --progress --force <revision>` in the checkout step must precede the exact `git log -1 --format=%H` command record and its full SHA. Additional `[command]` records for `git log -1 --format=%H` or `git rev-parse [--verify] HEAD`, with or without `-c protocol.version=2`, must return that SHA on the next line. Any `HEAD is now at …` summary must match its prefix.

The remaining allowed Git forms are the pinned checkout action's setup records before checkout (including fetch of the selected revision and the Git version output), its credential cleanup records after the required HEAD read, and its two indented detached-HEAD help lines between checkout and that read. These exceptions apply within the checkout step. An unrecognized visible Git record excludes the part. Commands with wrappers, quoting or shell syntax beyond these log forms are outside this check. The verifier relies on the caller's review of how the workflow and actions produce the authenticated records.

The verifier binds the upload to the job log's single finalized receipt and checks that each artifact ID is claimed by only one verified job log. It then checks the artifact metadata's run, repository, revision, digest, size and download bytes. Historical artifact records have no attempt number. The verified job and its finalized upload establish that link. A replacement with a different ID cannot satisfy it.

## Output

Exit 0 writes `attestation.json` with the existing five fields, `evidence.json` with the selection and one record per planned part, and `reports/mutation-part-N/` for each verified part. It can succeed with zero verified parts. A failed or cancelled job, absent or ambiguous record, or invalid report ZIP excludes the affected part and records a reason. Parts claiming the same upload ID are all excluded. Other proven parts are retained, even after an unrelated cancellation. A malformed plan, mismatched attempt, malformed page envelope, incomplete page set or output failure exits 2. Consume output only after exit 0, and pass `--artifacts OUTPUT/reports --attempt OUTPUT/attestation.json` to the result helper.

The verifier writes and closes the attestation in a temporary file in the new output directory. Renaming it to `attestation.json` is the final publication step. A failed write, close or rename leaves no published attestation. Discard the entire output directory after any failed invocation.

The evidence includes the SHA-256 of each checked job log and records the finalized ZIP identity and digest when available. A part with an empty `reasons` list includes `report_files`, an exact map from archive-relative report paths to lowercase SHA-256 hashes. If moving or retaining an extracted report for later use, verify exact file membership and each digest against that part's record and preserve its attestation and selection. Reports are extracted into a new directory from the same ZIP bytes whose digest passed verification. The caller must keep the output immutable through result evaluation.

Extraction checks each member's local header, data descriptor when present, and byte range against the central directory. It verifies the complete stored or DEFLATE stream in bounded chunks and checks its uncompressed byte count and CRC. Each member record must end at the next local header or central directory.

Member paths may have up to 128 components, each up to 255 bytes in the filesystem encoding. The verifier rejects duplicate paths, file and directory conflicts, and distinct path prefixes that match after NFC normalization and case folding. In each part's private extraction directory, it also rejects a new member path or directory prefix that resolves to an existing entry. Shared directory prefixes must use the same spelling, and the extracted file and directory names must match the ZIP spellings exactly.

An `EILSEQ` or `ENAMETOOLONG` from looking up or creating a ZIP member file or directory prefix excludes that part. A lookup that returns `ENOENT` proceeds to exclusive creation. All other filesystem errors during extraction are fatal, including an unconfirmed collision reported during creation, a directory enumeration error, or a write or close error. Errors creating the output or staging directories, publishing a part, writing evidence or attestation, or cleaning up staging are also fatal.

Run the standalone fixtures with `python3 -I scripts/test-nightly-mutation-provenance.py`.
