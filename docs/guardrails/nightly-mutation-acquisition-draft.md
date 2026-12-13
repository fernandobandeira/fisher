# Draft acquisition for one nightly mutation attempt

Load `scripts/nightly-mutation-acquire` as a Python module, or use its
offline fixture command. This draft supplies raw records to the
[landed live verifier](nightly-mutation-live-draft.md) and preserves the result
of the [landed classifier](nightly-mutation-result-draft.md) for a separate
consumer.

## Trusted inputs

Call `acquire(pinned_bytes, expected_pin_sha256, transport, output, scripts=...)`.
Give it the exact pin document bytes and a lowercase SHA-256 obtained
independently of those bytes. Use a new output directory and the scripts from
the trusted verifier revision. The document has these seven fields.

| Field | Value |
|---|---|
| `plan` | The existing 16-part plan for main, including the repository ID and name, workflow ID and path, revision and tree, run ID and attempt, and every planned part's job ID and name |
| `bounds` | The six independently established whole-second UTC fields from the live verifier draft |
| `attempt` | Pin for the exact run-attempt endpoint |
| `jobs` | Ordered list of pins for all attempt job pages, including queued jobs |
| `artifacts` | Ordered list of pins for all run artifact pages |
| `logs` | Pins keyed by decimal job ID for planned job log downloads |
| `zips` | Pins keyed by decimal artifact ID for report downloads |

Each response pin contains `url`, `status`, `next_url` and `sha256`.
The last field hashes the original response body bytes. Scope URLs to
`https://api.github.com/repos/OWNER/REPO/actions`. The resource paths follow
this table.

| Record | Resource path |
|---|---|
| Attempt | `/runs/R/attempts/A` |
| Job page | `/runs/R/attempts/A/jobs?page=N` |
| Artifact page | `/runs/R/artifacts?page=N` |
| Job log | `/jobs/ID/logs` |
| ZIP | `/artifacts/ID/zip` |

Page 1 comes first. Each page links to the next numbered resource and the last
has null `next_url`. Metadata responses use status 200. Download pins accept
status 200, 404 or 410. The artifact collection is run-scoped. The landed
verifier binds a ZIP to the selected attempt through the planned job, its
finalized upload receipt and the artifact record. The verifier checks the
metadata's attempt field when present.

The callable transport takes the exact resource URL and returns
`Response(url, acquired_at, status, next_url, body)`. Supply immutable byte
strings for the body. The response metadata comes from the injected transport.
Report an unavailable resource as an authenticated HTTP response when available
or raise `OSError`, `KeyError` or `AcquisitionError` for a failed read.
Every response is bound to the trusted observation time and original body pin.
Treat `acquired_at` as the authenticated time of the complete observation.
The fixture contract uses one timestamp for all responses in that observation.
The attempt's aggregate `updated_at` has no role in the bound.

For the offline CLI, place `responses.json` and its numbered `.bin` bodies in
the transport directory. The index maps each exact resource URL to an object
with `url`, `acquired_at`, `status`, `next_url`, and `file`. The filename
is made of decimal digits followed by `.bin`. The command prints the original
acquisition receipt digest on successful publication.

```sh
python3 -IB scripts/nightly-mutation-acquire --scripts scripts \
    acquire PIN.json PIN_SHA256 FIXTURE_TRANSPORT NEW_ACQUISITION
python3 -IB scripts/nightly-mutation-acquire --scripts scripts \
    inspect ACQUISITION ACQUISITION_RECEIPT_SHA256
```

## Acquisition and classification

The acquisition helper checks the attempt against the trusted plan and bounds,
then checks the ordered pagination chain and lets the landed provenance reader
check counts and planned job presence. It retains the original response bodies
without reserializing any API JSON. Missing or contradictory required evidence
aborts the observation. An unavailable or rejected download supplies no file
to the verifier. It affects only the parts that need it. The landed checks
retain the scope of errors in individual job and artifact records.

A successful acquisition publishes `receipt.json` with the pinned selection
and bounds, requested resources in acquisition order, response pins, retained
paths and errors, and the hashes of the complete file set. Files under
`source/` have the layout expected by the landed verifier. Authenticated
404 and 410 bodies go under `unavailable/`. Transport failures have no retained
body and carry a reason in the request record. An absent download pin leaves
the corresponding file unavailable to verification. The attestation, part
diagnostics, accepted reports and any quarantined reports go under
`attested/`. The receipt is published last. Consume the directory only after
successful return and pin the returned receipt digest outside that directory.

Call `classify(acquisition, receipt_sha256, new_output, run_result, scripts=...)`
to verify the retained file hashes before and after the helper invocation.
The trusted invocation adapter takes the result options and selection. It runs
the landed result helper against the selected checkout and returns the original
stdout and stderr bytes with the exit code. The result helper validates the
capture against the attested parts and the independently pinned tree. A pass
also requires a separately verified successful end. A verified failure can be
published while a sibling is queued.

Classification publishes its own receipt with the original helper exit, stdout
digest, interpreted status, verified parts and reasons. It binds these to the
acquisition receipt digest, selection and bounds. Retain both receipt digests
separately from the evidence. On handoff, verify both receipts against their
trusted digest pins and check each retained file hash, the link from
classification to acquisition, and the shared selection and bounds. Once those
checks pass, use only the classification receipt's `status` as the verdict.
The `helper_exit` field and raw `stdout.json` are audit records.
Keep separate observations even when their run and attempt IDs match. A consumer
can re-run classification from the retained acquisition with the same trusted
checkout and inventory. Classification captures are audit inputs to recovery.

## Scope

The fixture transport models an independently pinned read. Hosted endpoint
authentication, download redirect resolution and consistent pagination during
API changes require a reviewed caller. The fixture plan models matrix
authority and the fixture result runner supplies synthetic checkout identity
and a separately obtained unsplit inventory. The package provides owner-only
local files and content hashes. A deployed consumer needs independently
retained receipt digests and storage with the required immutability and crash
durability. The slice supplies evidence for separate incident handling,
notification, retry and activation work.

Run the standalone controls with
`python3 -IB scripts/test-nightly-mutation-acquire.py`. When keeping the
three import files separate from the pinned scripts, pass the pinned
`scripts/` directory as the first argument.
