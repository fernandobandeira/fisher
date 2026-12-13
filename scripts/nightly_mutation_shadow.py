"""Verify original shadow uploads before naming the local reports for the guard."""

from collections import Counter
from hashlib import sha256
from pathlib import Path
import runpy
from struct import error as StructError
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from zipfile import BadZipFile
import zlib

from nightly_mutation_schedule import PARTS, check_consumer, physical_name

SCRIPTS = Path(__file__).resolve().parent
LIVE = runpy.run_path(str(SCRIPTS / "nightly-mutation-live"))


def verify_parts(current, admission, plan_path, source, output, *, expected_plan, bounds):
    """The caller authenticates plan, bounds, complete raw pages and ID downloads."""
    revision, tree = check_consumer(current, admission)
    prov = LIVE["load_script"]("shadow_provenance", SCRIPTS / "nightly-mutation-provenance")
    result = LIVE["load_script"]("shadow_result", SCRIPTS / "nightly-mutation-result")
    guard = result.load_guard(SCRIPTS.parent)
    plan, _, _, window = LIVE["attempt_window"](prov, plan_path, source, expected_plan, bounds)
    workflow = current.workflow
    expected = {"revision": revision, "tree": tree, "run_id": current.run_id,
                "run_attempt": current.run_attempt, "workflow_id": workflow.workflow_id,
                "workflow_path": workflow.path, "event": current.event, "head_branch": "main",
                "repository": workflow.repository, "repository_id": workflow.repository_id}
    prov.fields(plan, expected)
    prov.require(bounds["selected_at"] == admission.at
                 and bounds["attempt_started_at"] <= admission.at,
                 "Bounds do not belong to the independently selected attempt.")
    jobs = prov.read_index(source / "jobs.json", "jobs")
    artifacts = prov.read_index(source / "artifacts.json", "artifacts")
    name_counts = Counter()
    # Include names from malformed rows that could not be indexed by ID.
    for path in [source / "artifacts.json", *source.glob("artifacts.*.json")]:
        for row in prov.read_object(path)["artifacts"]:
            if isinstance(row, prov.Object):
                names = [row.get("name"), *row.duplicates.get("name", [])]
                name_counts.update(name for name in names if isinstance(name, str))
    prov.require(all(entry["job_id"] in jobs for entry in plan["parts"]),
                 "Authenticated jobs pages omit a planned job.")
    prov.require(all(row["job_name"] == f"Shadow nightly part {row['part']}" for row in plan["parts"]),
                 "Unexpected planned shadow job name.")
    api = f"https://api.github.com/repos/{workflow.repository}/actions"
    first = (None if bounds["first_execution_at"] is None
             else prov.timestamp(bounds, "first_execution_at"))
    selected = prov.timestamp(bounds, "selected_at")
    records, uploads = {}, {}
    for binding in plan["parts"]:
        part, job_id = binding["part"], binding["job_id"]
        label = physical_name(current, part)
        record = records[part] = {"job_id": job_id, "job_name": binding["job_name"],
                                  "physical_name": label, "reasons": []}
        try:
            job = prov.record_for(jobs, job_id, "job")
            steps = prov.job_steps(job, plan, binding, window, api)
            prov.require(selected <= steps[2][0], "Job started before selection.")
            raw_log = prov.read_bytes(source / "jobs" / f"{job_id}.log", "job log")
            record["job_log_sha256"] = sha256(raw_log).hexdigest()
            receipt = prov.verify_log(raw_log, plan, binding, label, steps)
            artifact_id, digest, size = receipt
            record.update(artifact_id=artifact_id, artifact_digest=digest, artifact_size=size,
                          checkout_revision=revision, shard=f"{part}/{PARTS}")
            uploads[part] = (receipt, steps[1]["upload"])
            prov.require(first is not None and first <= steps[1]["execute"][0],
                         "Missing or inconsistent independent first execution bound.")
        except (KeyError, AttributeError, TypeError, RecursionError, ValueError) as error:
            record["reasons"].append(f"Job or finalized upload: {error}")

    counts = Counter(receipt[0] for receipt, _ in uploads.values())
    output.mkdir(mode=0o700)
    reports = output / "reports"
    reports.mkdir()
    for part, (receipt, upload_window) in uploads.items():
        record = records[part]
        if record["reasons"]:
            continue
        label, artifact_id = record["physical_name"], receipt[0]
        try:
            prov.require(counts[artifact_id] == 1 and name_counts[label] == 1,
                         "Ambiguous finalized artifact ID or physical name.")
            artifact = prov.record_for(artifacts, artifact_id, "artifact")
            prov.verify_artifact(artifact, receipt, label, plan, api, upload_window)
            raw = prov.read_bytes(source / "artifacts" / f"{artifact_id}.zip", "report ZIP")
            prov.require(len(raw) == receipt[2] and "sha256:" + sha256(raw).hexdigest() == receipt[1],
                         "Downloaded ZIP differs from the finalized upload.")
            with TemporaryDirectory(dir=output) as staging:
                directory = Path(staging)
                digests = prov.extract_report(raw, directory)
                prov.require(LIVE["report_hashes"](directory) == digests,
                             "Extracted report bytes changed.")
                LIVE["check_watchdog_shape"](result, directory / guard.KILL_LOG, guard)
                directory.rename(reports / f"mutation-part-{part}")
            record["report_files"] = digests
        except (KeyError, AttributeError, TypeError, RecursionError, ValueError, OSError, BadZipFile,
                EOFError, OverflowError, RuntimeError, StructError, zlib.error) as error:
            record["reasons"].append(f"Artifact or report: {error}")
    LIVE["publish_attestation"](prov, output, plan, bounds, records)
    return records


def classify(current, admission, plan_path, source, output, *, expected_plan, bounds, run_result):
    """Reverify this attempt and capture the unchanged result helper's verdict."""
    bounds = dict(bounds)
    verify_parts(current, admission, plan_path, source, output,
                 expected_plan=expected_plan, bounds=bounds)
    revision, tree = check_consumer(current, admission)
    prov = LIVE["load_script"]("shadow_provenance", SCRIPTS / "nightly-mutation-provenance")
    result = LIVE["load_script"]("shadow_result", SCRIPTS / "nightly-mutation-result")
    options = SimpleNamespace(revision=revision, run_id=current.run_id, run_attempt=current.run_attempt,
                              attempt=output / "attestation.json", artifacts=output / "reports")
    hashes = LIVE["report_hashes"](output)
    process = run_result(options, tree)
    prov.require(type(process.stdout) is bytes and type(process.stderr) is bytes,
                 "Result invocation must supply the original captured bytes.")
    digest = sha256(process.stdout).hexdigest()
    prov.require(LIVE["report_hashes"](output) == hashes, "Verified report handoff changed.")
    verdict = result.validate_result(options, tree, process.stdout, process.returncode,
                                     expected_stdout_sha256=digest)
    if verdict["status"] == "passed" and bounds["attempt_conclusion"] != "success":
        verdict["status"] = "unknown"
        verdict["reasons"].insert(0, "A verified successful end is required to accept a pass.")
    (output / "result-stdout.json").write_bytes(process.stdout)
    (output / "result-stderr.log").write_bytes(process.stderr)
    verdict.update(helper_exit=process.returncode, stdout_sha256=digest)
    prov.write_json(output / "verdict.json", verdict)
    return verdict
