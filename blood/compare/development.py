"""Replay the same depth-2 perft assertion edit in isolated, warm build trees."""

import json
import re
from statistics import median

from common import CARGO, HERE, rust_version, sha256


def check_test(side, mode, status, output, fault, stderr=""):
    if side == "rust":
        if fault:
            if status != 101 or "assertion `left == right` failed" not in stderr or not re.search(
                r"1 failed;", output
            ) or "routine-edit executed" not in stderr:
                raise ValueError("Rust fault must fail its assertion after compiling")
        elif status != 0 or "1 passed; 0 failed;" not in output or "routine-edit executed" not in stderr:
            raise ValueError("Rust run must pass and print its execution marker")
        return "executed"

    try:
        report = json.loads(output)
        choice, = report["choices"]
        observation = choice["observation"]
        if (
            choice["name"] != "compare.routine_edit" or report["picked"] != 1
            or any(report[field] for field in ("omitted", "skipped", "refused"))
            or choice["cases"] != 1 or observation["ran"] != 1 or report["exit_code"] != status
        ):
            raise ValueError("expected one observed test case")
    except (KeyError, TypeError, ValueError) as error:
        raise ValueError("Blood execution marker is missing or invalid in the test report") from error
    if fault:
        if (
            status != 1 or report["failed"] != 1 or report["executed"] != 1 or report["cached"] != 0
            or choice["cached"] is not False or observation["stop"] != "Failed"
            or "assert failed" not in observation["detail"]
        ):
            raise ValueError("Blood fault must execute and fail its assertion")
        return "executed"

    if status != 0 or report["passed"] != 1 or report["failed"] != 0 or observation["stop"] != "Complete":
        raise ValueError("Blood test did not pass")
    if report["executed"] == 1 and report["cached"] == 0 and choice["cached"] is False:
        return "executed"
    if mode == "default" and report["executed"] == 0 and report["cached"] == 1 and choice["cached"] is True:
        return "cached verdict"
    raise ValueError("Blood execution marker does not support the requested run mode")


def test_edit(side, fen, depth_one, depth_two):
    if side == "rust":
        header = f'''
#[test]
fn routine_edit() {{
    eprintln!("routine-edit executed");
    let position = Position::from_fen("{fen}").unwrap();
    assert_eq!(perft(&position, 1).unwrap(), {depth_one});'''
        added = f"\n    assert_eq!(perft(&position, 2).unwrap(), {depth_two});"
    else:
        header = f'''
test "routine_edit" {{
    let position = match rules.from_fen("{fen}") {{
        Option.Some(parsed) => parsed
        Option.None => {{ assert false; rules.starting() }}
    }}
    assert perft(position, 1) == {depth_one}'''
        added = f"\n    assert perft(position, 2) == {depth_two}"
    return header + "\n}\n", header + added + "\n}\n"


def time_work(evidence, side, folder, test_file, command, fen, counts, pair):
    template = "rules-probe.rs" if side == "rust" else "rules-probe.blood.in"
    original = (HERE / template).read_text(encoding="utf-8")
    baseline, edited = test_edit(side, fen, int(counts["D1"]), int(counts["D2"]))
    _, fault = test_edit(side, fen, int(counts["D1"]), int(counts["D2"]) + 1)
    steps = (
        ("baseline", baseline, "forced", False),
        ("edited", edited, "forced", False),
        ("unchanged-default", edited, "default", False),
        ("unchanged-forced", edited, "forced", False),
        ("fault", fault, "default", True),
        ("restored", edited, "forced", False),
    )
    records = []
    for stage, content, mode, broken in steps:
        text = original + content
        if not test_file.exists() or test_file.read_text(encoding="utf-8") != text:
            test_file.write_text(text, encoding="utf-8")
        overrides = {"BLOOD_NO_VERDICT_CACHE": "1"} if side == "blood" and mode == "forced" else {}
        result = evidence.run(
            f"{side}-edit-{pair}-{stage}", command, folder, overrides=overrides, check=False,
        )
        try:
            observed = check_test(side, mode, result.status, result.stdout, broken, result.stderr)
        except ValueError as error:
            raise ValueError(f"{side} pair {pair} {stage}: {error}. See commands.jsonl") from error
        records.append({
            "stage": stage, "seconds": result.seconds, "observation": observed,
            "input_sha256": sha256(test_file), "exit_status": result.status,
        })
    return records


def measure_edit(evidence, source, args):
    # Import here to let the comparison CLI and its unit tests share the fixture reader.
    from compare import blood_rules_workspace, perft_cases

    fen, counts = next(perft_cases(source))
    rust_version(evidence, source)
    rust_example = source / "crates/rules/examples"
    rust_example.mkdir(exist_ok=True)
    rust_file = rust_example / "comparison.rs"
    if not args.rust_only:
        blood = blood_rules_workspace(evidence, args.blood_rules.resolve())
    evidence.manifest["development"] = {
        "slice": "add the published depth-2 perft assertion for the starting position",
        "build_settings": {"rust": {"profile": "test", "rules_opt_level": 3}},
        "pairs": [],
    }
    if not args.rust_only:
        evidence.manifest["development"]["build_settings"]["blood"] = {"profile": "dev", "opt_level": 0}
    evidence.save_manifest()
    for pair in range(1, args.pairs + 1):
        rust_file.unlink(missing_ok=True)
        rust_target = evidence.directory / f"cargo-target-{pair}"
        rust_command = [
            *CARGO, "test", "--locked", "-p", "rules", "--target-dir", rust_target,
            "--example", "comparison", "routine_edit", "--", "--exact", "--nocapture",
        ]
        experiments = {"rust": (source, rust_file, rust_command)}
        if not args.rust_only:
            blood_file = blood / "compare/main.blood"
            blood_file.unlink(missing_ok=True)
            store = evidence.directory / f"blood-store-{pair}"
            experiments["blood"] = (blood, blood_file, [
                "blood", "--db", store, "--json", "test", "compare.routine_edit",
            ])
        order = list(experiments) if pair % 2 else list(reversed(experiments))
        records = {"pair": pair, "order": order}
        for side in order:
            records[side] = time_work(evidence, side, *experiments[side], fen, counts, pair)
        evidence.manifest["development"]["pairs"].append(records)
        evidence.save_manifest()
    all_pairs = evidence.manifest["development"]["pairs"]
    for side in experiments:
        groups = {}
        for pair in all_pairs:
            for observation in pair[side]:
                key = f"{observation['stage']} ({observation['observation']})"
                groups.setdefault(key, []).append(observation["seconds"])
        evidence.manifest["development"][f"{side}_median_seconds"] = {
            key: median(samples) for key, samples in groups.items()
        }
    evidence.save_manifest()
