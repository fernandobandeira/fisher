#!/usr/bin/env python3
"""Compare Fisher executables against the pinned Rust control and its witnesses."""

import argparse
import itertools
import json
import os
from pathlib import Path
import re
import runpy
import shutil
from statistics import median
import subprocess
import sys

from common import (
    BLOOD, CARGO, CONTROL, CONTROLLED_CPU, HERE, IGNORED, ROOT, Evidence, archive_control, blood_version,
    build_control, sha256, snapshot,
)

PERFT = "verification/expectations/perft/perft.epd"
MOVE_ORDER = "verification/expectations/legal-move-order/moves.tsv"
COMPARE_PACKAGE = 'Package { name: "compare", deps: [Dep { name: "rules" }] }\n'
TEST_WORKSPACE = f'Workspace {{ toolchain: "{BLOOD}", members: ["rules", "compare"] }}\n'


def fixture_lines(path):
    return [
        line.strip() for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]


def perft_cases(root):
    for row in fixture_lines(root / PERFT):
        fen, *counts = map(str.strip, row.split(";"))
        yield fen, dict(field.split() for field in counts)


def rules_cases(root, depth):
    for index, (fen, counts) in enumerate(perft_cases(root), 1):
        yield f"perft {index}", [str(depth), fen], [counts[f"D{depth}"]]

    lines = fixture_lines(root / MOVE_ORDER)
    rows = iter(line.split("\t") for line in lines)
    for kind, name, fen, position_hash, count in rows:
        if kind != "position":
            raise ValueError("expected a position row in the staged legal move order")
        expected = [f"{fen}\t{int(position_hash, 16)}"]
        for _ in range(int(count)):
            kind, move, after, after_hash = next(rows, [])
            if kind != "move":
                raise ValueError(f"{name}: expected a move row")
            expected.append(f"{move}\t{after}\t{int(after_hash, 16)}")
        yield name, ["moves", fen], expected


def bench_signature(output, positions):
    lines = output.splitlines()
    if len(lines) != positions + 1:
        raise ValueError(f"expected {positions} bench position reports and one total")
    nodes = []
    for index, line in enumerate(lines[:-1], 1):
        match = re.fullmatch(rf"Position {index}: ([1-9][0-9]*)", line)
        if not match:
            raise ValueError(f"invalid bench position {index}: {line!r}")
        nodes.append(int(match[1]))
    total = re.fullmatch(r"Nodes searched\s*:\s*([1-9][0-9]*)", lines[-1])
    if not total or int(total[1]) != sum(nodes):
        raise ValueError(f"bench total does not equal the position counts: {lines[-1]!r}")
    return nodes


def require_equal(expected, actual, label):
    missing = object()
    for index, (left, right) in enumerate(itertools.zip_longest(expected, actual, fillvalue=missing), 1):
        if left != right:
            wanted = "<missing>" if left is missing else repr(left)
            received = "<missing>" if right is missing else repr(right)
            raise ValueError(f"{label} {index}: expected {wanted}, received {received}")


def provided_binary(evidence, path, name):
    path = path.resolve(strict=True)
    if not path.is_file() or not os.access(path, os.X_OK):
        raise ValueError(f"not an executable: {path}")
    copy = evidence.directory / name
    shutil.copy2(path, copy)
    evidence.manifest[f"{name}_sha256"] = sha256(copy)
    evidence.save_manifest()
    return copy


def build_blood(evidence, rust, *, controlled=False):
    project = evidence.directory / "blood-source"
    source = project / "blood"
    if not controlled:
        # Keep verification/ beside blood/ for build-time inputs that use relative paths.
        project.mkdir()
        shutil.copytree(rust / "verification", project / "verification")
        shutil.copytree(ROOT / "blood", source, ignore=lambda path, names: [
            *IGNORED(path, names), *({"compare"} & set(names) if Path(path) == ROOT / "blood" else ()),
        ])
        evidence.manifest["blood_source"] = {
            path.relative_to(source).as_posix(): sha256(path)
            for path in sorted(source.rglob("*")) if path.is_file()
        }
        blood_version(evidence, source)
    name = "blood_controlled" if controlled else "blood_default"
    engine = evidence.directory / ("blood-fisher-controlled" if controlled else "blood-fisher")
    store = source / (".blood-controlled" if controlled else ".blood")
    default_cpu = "x86-64-v3" if evidence.manifest["machine"] in ("x86_64", "AMD64") else "Blood target default"
    evidence.record_build(name, opt_level=3, overflow_checks=True,
                          target_cpu=CONTROLLED_CPU if controlled else default_cpu)
    evidence.run(
        f"build-{name}", ["blood", "--db", store, "build", "fisher.main", "--opt=3", "-o", engine],
        source, overrides={"BLOOD_CPU": CONTROLLED_CPU} if controlled else None,
    )
    digest = sha256(engine)
    if not controlled:
        evidence.manifest["blood_binary_sha256"] = digest
    evidence.record_build(name, binary_sha256=digest)
    return engine


def blood_rules_workspace(evidence, source):
    folder = evidence.directory / "blood-rules"
    folder.mkdir()
    snapshot(evidence, source, folder / "rules", "blood_rules_source")
    (folder / "workspace.blood").write_text(TEST_WORKSPACE, encoding="utf-8")
    package = folder / "compare"
    package.mkdir()
    (package / "package.blood").write_text(COMPARE_PACKAGE, encoding="utf-8")
    blood_version(evidence, folder)
    return folder


def build_blood_probe(evidence, source):
    folder = blood_rules_workspace(evidence, source)
    shutil.copy2(HERE / "rules-probe.blood.in", folder / "compare/main.blood")
    binary = evidence.directory / "blood-rules-probe"
    evidence.run(
        "build-blood-probe", ["blood", "--db", folder / ".blood", "build", "compare.main", "--opt=3", "-o", binary],
        folder,
    )
    evidence.manifest["blood_rules_probe_sha256"] = sha256(binary)
    evidence.save_manifest()
    return binary


def check_rules(evidence, source, args):
    rust_example = source / "crates/rules/examples"
    rust_example.mkdir(exist_ok=True)
    shutil.copy2(HERE / "rules-probe.rs", rust_example / "comparison.rs")
    evidence.run("build-rust-probe", [*CARGO, "build", "--locked", "--release", "-p", "rules", "--example",
                                     "comparison"], source)
    probes = {"rust": source / "target/release/examples/comparison"}
    if args.rules_probe:
        probes["candidate"] = provided_binary(evidence, args.rules_probe, "candidate-rules")
    elif not (args.control_only or args.engine):
        snapshot_path = evidence.directory / "blood-source/blood/rules"
        rules = snapshot_path if snapshot_path.is_dir() else ROOT / "blood/rules"
        probes["blood"] = build_blood_probe(evidence, rules)
    elif args.engine:
        raise ValueError("supply --rules-probe with --engine to check its rules")
    cases = list(rules_cases(source, args.perft_depth))
    for side, probe in probes.items():
        for index, (name, request, expected) in enumerate(cases, 1):
            result = evidence.run(f"{side}-rules-{index}", [probe, *request], source, timeout=120)
            require_equal(expected, result.stdout.splitlines(), f"{side} {name} report")
    count_perft = len(list(perft_cases(source)))
    evidence.manifest["rules"] = {
        "implementations": list(probes), "perft_depth": args.perft_depth, "perft_positions": count_perft,
        "staged_positions": len(cases) - count_perft,
    }
    evidence.save_manifest()


def check_bench(evidence, source, engines, samples, *, controlled=False):
    positions = len(list(perft_cases(source)))
    signature = evidence.manifest["bench"]["nodes_by_position"] if controlled else None
    key = "controlled_bench" if controlled else "bench"
    records = {side: [] for side in engines}
    for repeat in range(samples + 1):
        order = list(reversed(engines)) if repeat > 0 and repeat % 2 == 0 else list(engines)
        for side in order:
            result = evidence.run(
                f"{side}-{key}-{repeat}", [engines[side], "bench"], source, timeout=300,
            )
            try:
                nodes = bench_signature(result.stdout, positions)
            except ValueError as error:
                raise ValueError(f"{side} bench stdout, run {repeat}: {error}") from error
            if signature is None:
                signature = nodes
            require_equal(signature, nodes, f"{side} bench position")
            if repeat:
                records[side].append(result.seconds)
    total = sum(signature)
    result = {"nodes_by_position": signature, "nodes": total, "seconds": records}
    result["median_nodes_per_second"] = {
        side: median(total / sample for sample in times) for side, times in records.items()
    }
    if len(engines) > 1:
        rates = result["median_nodes_per_second"]
        result["candidate_over_rust"] = rates["candidate"] / rates["rust"]
    evidence.manifest[key] = result
    evidence.save_manifest()


def normalized_reply(line):
    if re.match(r"^info depth ", line):
        return re.sub(r"\b(nps|time) [0-9]+\b", r"\1 <elapsed>", line)
    return line


def finished_nodes(search):
    reports = [
        match[1] for line in search["replies"]
        if (match := re.match(r"^info depth 5 .*?\bnodes ([0-9]+)\b", line))
    ]
    if len(reports) != 1:
        raise ValueError(f"{search['fen']}: expected one depth-5 node report")
    return int(reports[0])


def check_uci(evidence, source, engines):
    capture = {}
    handshakes = {}
    for side, engine in engines.items():
        result = evidence.run(
            f"{side}-uci-capture", [sys.executable, "-B", HERE / "capture_uci.py", source, engine],
            source, timeout=900,
        )
        if result.stderr:
            raise ValueError(f"{side}: unexpected stderr during UCI capture")
        records = [json.loads(line) for line in result.stdout.splitlines()]
        if not records or not records[0].get("handshake"):
            raise ValueError(f"{side}: missing UCI handshake")
        handshakes[side] = records[0]["handshake"]
        capture[side] = records[1:]
    expected_searches = 2 * len(list(perft_cases(source)))
    for side, searches in capture.items():
        if len(searches) != expected_searches:
            raise ValueError(f"{side}: expected {expected_searches} UCI searches")
        if bench := evidence.manifest.get("bench"):
            depth_five = [finished_nodes(search) for search in searches if search["limit"] == "depth 5"]
            require_equal(bench["nodes_by_position"], depth_five, f"{side} UCI bench position")
        if side != "rust":
            require_equal(handshakes["rust"], handshakes[side], "UCI handshake line")
            for reference, measured in zip(capture["rust"], searches):
                label = f"{reference['fen']} {reference['limit']} UCI response"
                require_equal(
                    [normalized_reply(line) for line in reference["replies"]],
                    [normalized_reply(line) for line in measured["replies"]],
                    label,
                )
    evidence.manifest["uci"] = {
        "implementations": list(engines), "deterministic_searches_per_engine": expected_searches,
        "bench_agreement": "bench" in evidence.manifest,
    }
    evidence.save_manifest()


def executable_comparison(evidence, source, args):
    engines = {}
    if args.scope != "rules":
        engines["rust"] = build_control(evidence, source)
        if not args.control_only:
            engines["candidate"] = (
                provided_binary(evidence, args.engine, "candidate-fisher") if args.engine
                else build_blood(evidence, source)
            )
    if args.scope in ("rules", "all"):
        check_rules(evidence, source, args)
    if args.scope in ("bench", "all"):
        check_bench(evidence, source, engines, args.samples)
        if args.controlled_bench:
            controlled = {
                "rust": build_control(evidence, source, controlled=True),
                "candidate": build_blood(evidence, source, controlled=True),
            }
            check_bench(evidence, source, controlled, args.samples, controlled=True)
    if args.scope in ("uci", "all"):
        check_uci(evidence, source, engines)


def node_series(evidence, source, args):
    # Load the judges, fixtures and naming conventions from the pinned strength tooling.
    series = runpy.run_path(str(source / "strength/tools/series"))
    openings = series["select_openings"](fixture_lines(series["OPENINGS"]), args.first, args.count)
    pgn = evidence.directory / "games.pgn"
    if args.pgn:
        shutil.copyfile(args.pgn, pgn)
        measured = args.candidate_sha256
    else:
        opponent = build_control(evidence, source)
        measured_engine = (
            provided_binary(evidence, args.engine, "candidate-fisher") if args.engine
            else build_blood(evidence, source)
        )
        measured = sha256(measured_engine)
        version = evidence.run("fastchess-version", ["fastchess", "--version"], source).stdout
        if "1.8.3" not in version or "d7b47e8" not in version:
            raise ValueError(f"expected fastchess 1.8.3 d7b47e8, received {version.strip()!r}")
        for name, binary in (("measured", measured_engine), ("opponent", opponent)):
            shutil.copy2(binary, evidence.directory / name)
        shutil.copy2(series["OPENINGS"], evidence.directory / "openings.epd")
        evidence.manifest["series"] = {
            "first": args.first, "count": args.count, "nodes_per_move": args.nodes,
            "fastchess": version.strip(), "candidate_sha256": measured,
            "openings_sha256": sha256(evidence.directory / "openings.epd"), "mode": "played",
        }
        evidence.save_manifest()
        evidence.run("fastchess", [
            "fastchess",
            "-engine", "cmd=./measured", f"name=measured-{measured}", f"nodes={args.nodes}",
            "-engine", "cmd=./opponent", f"name=opponent-{CONTROL}", f"nodes={args.nodes}",
            "-each", "proto=uci",
            "-openings", "file=openings.epd", "format=epd", "order=sequential", f"start={args.first}",
            "-rounds", args.count, "-games", 2, "-concurrency", 1,
            "-pgnout", "file=games.pgn", "notation=uci", "append=false",
            "-autosaveinterval", 0, "-ratinginterval", 0,
        ], evidence.directory, timeout=args.timeout)

    games = series["read_games"](pgn, openings, args.first, measured, CONTROL)
    missing = series["missing_games"](games, args.first, args.count)
    if missing:
        raise ValueError(f"missing games: {missing}")
    game_data = evidence.directory / "games.jsonl"
    game_data.write_bytes(series["game_bytes"](games[key] for key in sorted(games)))
    result = evidence.manifest.setdefault("series", {
        "first": args.first, "count": args.count, "candidate_sha256": measured, "mode": "replay",
    })
    result["games_sha256"] = sha256(game_data)
    evidence.save_manifest()
    series["check_identical_games"](games, args.first, args.count, replay=bool(args.pgn))


def positive(value):
    number = int(value)
    if number < 1:
        raise argparse.ArgumentTypeError("must be positive")
    return number


def arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="mode", required=True)
    commands.add_parser("control", help="build only the pinned Rust engine")
    check = commands.add_parser("check", help="check rules, bench and deterministic UCI transcripts")
    candidate = check.add_mutually_exclusive_group()
    candidate.add_argument("--engine", type=Path, help="use an existing candidate executable")
    candidate.add_argument("--control-only", action="store_true", help="qualify only the Rust control")
    check.add_argument("--rules-probe", type=Path, help="use an existing candidate rules probe")
    check.add_argument("--scope", choices=("all", "rules", "bench", "uci"), default="all")
    check.add_argument("--samples", type=positive, default=5, help="timed bench runs per executable")
    check.add_argument("--controlled-bench", action="store_true",
                       help="also bench both engines with generic CPU targets and checked overflow")
    check.add_argument("--perft-depth", type=int, choices=range(1, 6), default=3)
    series = commands.add_parser("series", help="play or validate paired games under a node limit")
    series.add_argument("--engine", type=Path)
    series.add_argument("--first", type=positive, default=1)
    series.add_argument("--count", type=positive, default=1)
    series.add_argument("--nodes", type=positive, default=1000)
    series.add_argument("--timeout", type=positive, default=120)
    series.add_argument("--pgn", type=Path, help="replay completed paired games without starting fastchess")
    series.add_argument("--candidate-sha256", help="candidate identity recorded in the replay PGN")
    development = commands.add_parser("development", help="time the same staged test edit on both implementations")
    development.add_argument("--pairs", type=positive, default=3)
    development.add_argument("--rust-only", action="store_true")
    development.add_argument("--blood-rules", type=Path, default=ROOT / "blood/rules")
    for command in commands.choices.values():
        command.add_argument("output", type=Path, help="new directory outside the checkout")
    args = parser.parse_args()
    if args.mode == "series" and (args.pgn or args.candidate_sha256):
        if args.engine or not args.pgn or not re.fullmatch(r"[0-9a-f]{64}", args.candidate_sha256 or ""):
            parser.error("replay requires --pgn and --candidate-sha256, without --engine")
    if args.mode == "check":
        if args.controlled_bench and (args.scope not in ("all", "bench") or args.engine or args.control_only):
            parser.error("--controlled-bench requires a bench scope and builds both engines from source")
        if args.control_only and args.rules_probe:
            parser.error("--control-only cannot accept --rules-probe")
        if args.engine and args.scope in ("all", "rules") and not args.rules_probe:
            parser.error("--engine requires --rules-probe when rules are checked")
    return args


def main():
    args = arguments()
    evidence = None
    try:
        evidence = Evidence(args.output, args.mode)
        source = archive_control(evidence)
        if args.mode == "control":
            build_control(evidence, source)
        elif args.mode == "check":
            executable_comparison(evidence, source, args)
        elif args.mode == "series":
            node_series(evidence, source, args)
        elif args.mode == "development":
            from development import measure_edit

            measure_edit(evidence, source, args)
        evidence.manifest["result"] = "pass"
        evidence.save_manifest()
        print(f"{args.mode}: passed. Evidence in {evidence.directory}")
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        if evidence is not None:
            evidence.manifest.update(result="failed", error=str(error))
            evidence.save_manifest()
        print(f"{args.mode}: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
