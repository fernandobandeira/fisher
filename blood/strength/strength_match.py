"""Build the two engines and hand play and replay to Fisher's pinned judges."""

import argparse
from contextlib import contextmanager
from hashlib import sha256
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import json
import os
from pathlib import Path
import platform
import re
import shlex
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[2]
CONTROL = "8deb2807e876d4f432a8ace03ba0bf291c396149"
RUST = "+1.99.1"
BLOOD = "0.0.25"
# Match the build environment policy in blood/compare/common.py.
BUILD_ENV_PREFIXES = ("BLOOD_", "CARGO_BUILD_", "CARGO_PROFILE_", "CARGO_TARGET_", "RUSTC_")
BUILD_ENV_KEYS = {"RUSTC", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_INCREMENTAL"}
JUDGE_PATHS = (
    "strength/tools/clocked-sprt",
    "strength/tools/clocked_sprt.py",
    "strength/tools/sprt_statistic.py",
    "strength/tools/check-clock-match",
    "strength/positions/openings.epd",
    "strength/positions/series-openings.epd",
)


def git(*args, **options):
    return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=ROOT, **options)


def revision(ref):
    return git("rev-parse", "--verify", "--end-of-options", f"{ref}^{{commit}}", text=True).strip()


def require_candidate(commit):
    if commit == CONTROL:
        raise ValueError("The measured revision must be a Blood candidate")
    try:
        git("cat-file", "-e", f"{commit}:blood/workspace.blood", stderr=subprocess.DEVNULL)
    except subprocess.CalledProcessError as error:
        raise ValueError(f"Blood candidate {commit} is missing blood/workspace.blood") from error


def archive(commit, source, *paths):
    tar = source / "source.tar"
    git("archive", "-o", tar, commit, "--", *paths)
    subprocess.run(["tar", "-xf", tar], cwd=source, check=True)
    tar.unlink()


@contextmanager
def pinned_tools():
    with TemporaryDirectory(prefix="fisher-strength-judge-") as directory:
        source = Path(directory)
        archive(CONTROL, source, *JUDGE_PATHS)
        sys.path.insert(0, str(source / "strength/tools"))
        try:
            yield source
        finally:
            sys.path.pop(0)


def load_script(path, name):
    loader = SourceFileLoader(name, str(path))
    module = module_from_spec(spec_from_loader(name, loader))
    loader.exec_module(module)
    return module


def build_environment(source):
    ignored = sorted(key for key in os.environ if key in BUILD_ENV_KEYS or key.startswith(BUILD_ENV_PREFIXES))
    environment = {key: value for key, value in os.environ.items() if key not in ignored}
    environment.update(BLOOD_TOOLCHAIN_AUTO="0", BLOOD_OFFLINE="1")
    cargo_home = source / (environment.get("CARGO_HOME") or Path.home() / ".cargo")
    for directory in (cargo_home, *(parent / ".cargo" for parent in source.resolve().parents)):
        if any((directory / name).is_file() for name in ("config", "config.toml")):
            raise ValueError("external Cargo config can override release settings. "
                             "Use an evidence directory and Cargo home without external config")
    return environment, ignored


def build_blood(commit, source, engine, environment):
    archive(commit, source, "blood")
    archive(CONTROL, source, "verification")
    workspace = source / "blood"
    for path in ("workspace.blood", "package.lock", "fisher/package.blood"):
        if not (workspace / path).is_file():
            raise ValueError(f"Blood candidate {commit} is missing blood/{path}")
    version = subprocess.check_output(["blood", "--version"], cwd=workspace, env=environment, text=True).strip()
    if not re.match(rf"^blood {re.escape(BLOOD)}(?:\s|$)", version):
        raise ValueError(f"Expected Blood {BLOOD}, got {version!r}")
    output = source / "fisher"
    subprocess.run(
        ["blood", "--db", source / "store", "--frozen", "build", "fisher.main", "--release", "-o", output],
        cwd=workspace, env=environment, check=True, stdout=sys.stderr,
    )
    shutil.copy2(output, engine)
    return version


def build_rust(source, engine, environment):
    archive(CONTROL, source)
    version = subprocess.check_output(["rustc", RUST, "-Vv"], cwd=source, env=environment, text=True).strip()
    target = source / "target"
    subprocess.run(
        ["cargo", RUST, "build", "--locked", "--release", "-p", "fisher", "--target-dir", target],
        cwd=source, env=environment, check=True, stdout=sys.stderr,
    )
    shutil.copy2(target / "release/fisher", engine)
    return version


def build_engine(commit, engine):
    if engine.name == "measured" and commit != CONTROL:
        language = "Blood"
    elif engine.name == "opponent" and commit == CONTROL:
        language = "Rust"
    else:
        raise ValueError(f"Unexpected {engine.name} commit {commit} for Blood candidate vs Rust control")
    with TemporaryDirectory(prefix="fisher-strength-build-", dir=engine.parent) as directory:
        source = Path(directory)
        environment, ignored = build_environment(source)
        if language == "Rust":
            compiler = build_rust(source, engine, environment)
            settings = {"target_cpu": "rustc target default", "overflow_checks": False,
                        "dependency_resolution": "locked", "external_cargo_config": "refused"}
        else:
            compiler = build_blood(commit, source, engine, environment)
            settings = {"target_cpu": "Blood target default", "overflow_checks": True,
                        "dependency_resolution": "frozen"}
    if not engine.is_file() or not os.access(engine, os.X_OK):
        raise ValueError(f"Build did not produce an executable: {engine}")
    identity = {"commit": commit, "language": language, "compiler": compiler,
                "sha256": sha256(engine.read_bytes()).hexdigest(),
                "build_settings": {"profile": "release", "opt_level": 3, **settings},
                "ignored_environment_names": ignored}
    engine.with_suffix(".json").write_text(json.dumps(identity, indent=2) + "\n")


def record_command(directory, command):
    (directory / "command.sh").write_text(shlex.join(map(str, command)) + "\n")


def configure_sprt(tool):
    pinned_fetch = tool.fetch_openings

    def fetch_openings(seed):
        measured, opponent = seed.split(":")
        if opponent != CONTROL:
            raise tool.Refused(f"The opponent must resolve to the Rust control {CONTROL}")
        require_candidate(measured)
        return pinned_fetch(seed)

    class RunState(tool.RunState):
        def start_match(self, command, **options):
            record_command(options["cwd"], command)
            return super().start_match(command, **options)

    tool.revision = revision
    tool.fetch_openings = fetch_openings
    tool.RunState = RunState


def run_sprt():
    with pinned_tools() as source:
        import clocked_sprt as judge

        tool = load_script(source / "strength/tools/clocked-sprt", "pinned_sprt_cli")
        configure_sprt(tool)
        # Only the build callable is replaced. The judge launches, validates and scores the games.
        judge.build = build_engine
        return tool.run()


def play_clock(tool, runner, evidence, part, openings, measured):
    build_engine(measured, evidence / "measured")
    build_engine(CONTROL, evidence / "opponent")
    cores = tool.runner_cores()
    concurrency = max(1, cores // 2)
    cpu = subprocess.check_output(
        ["lscpu"] if sys.platform == "linux" else ["sysctl", "-n", "machdep.cpu.brand_string"],
        text=True,
    )
    (evidence / "runner.txt").write_text(f"Available cores: {cores}\n{platform.platform()}\n{cpu}")
    if sys.platform == "linux":
        model = re.search(r"(?m)^Model name:[ \t]*(\S[^\r\n]*)", cpu)
        cpu_model = model[1].strip() if model else "unknown"
    else:
        cpu_model = cpu.strip() or "unknown"
    version = subprocess.check_output([runner, "--version"], text=True)
    (evidence / "fastchess-version.txt").write_text(version)
    shutil.copy2(tool.OPENINGS, evidence / "openings.epd")
    print(f"Playing {part.game_count} games at concurrency {concurrency}", flush=True)
    command = [
        str(runner), "-engine", "cmd=./measured", "name=fisher-a",
        "-engine", "cmd=./opponent", "name=fisher-b",
        "-each", "proto=uci", "tc=10/1", "timemargin=0",
        "-openings", "file=openings.epd", "format=epd", "order=sequential", f"start={part.opening_start(openings)}",
        "-rounds", str(part.game_count // 2), "-games", "2", "-concurrency", str(concurrency),
        "-pgnout", "file=games.pgn", "append=false", "timeleft=true", "latency=true",
        "-events", "file=-", "info=false", "-autosaveinterval", "0", "-ratinginterval", "0",
    ]
    record_command(evidence, command)
    status, deadline_reached, duration = tool.run_match(command, evidence)
    result = tool.PlayResult(part.number, status, deadline_reached, duration, cpu_model)
    (evidence / "part.json").write_text(json.dumps(vars(result)) + "\n")
    return result


def clock_part_identity(directory):
    identities = {}
    for seat, language in (("measured", "Blood"), ("opponent", "Rust")):
        engine = directory / seat
        record = json.loads(engine.with_suffix(".json").read_text())
        if not isinstance(record, dict) or record.get("language") != language:
            raise ValueError(f"{directory.name} {seat}: expected a {language} build record")
        commit = record.get("commit")
        if (not isinstance(commit, str) or not re.fullmatch(r"[0-9a-f]{40}", commit)
                or (commit == CONTROL) != (seat == "opponent")):
            raise ValueError(f"{directory.name} {seat}: invalid build commit")
        digest = sha256(engine.read_bytes()).hexdigest()
        if record.get("sha256") != digest:
            raise ValueError(f"{directory.name} {seat}: executable SHA-256 does not match its build record")
        identities[seat] = {"commit": commit, "language": language, "sha256": digest}
    return identities


def join_clock(tool, artifacts, evidence, openings):
    if artifacts == evidence or artifacts in evidence.parents:
        raise ValueError("the new evidence directory must be outside the part artifacts")
    first, second = (clock_part_identity(artifacts / f"clock-match-{part.number}") for part in tool.match_parts())
    for seat in first:
        if first[seat]["commit"] != second[seat]["commit"]:
            raise ValueError(f"clock-match parts disagree on the {seat} commit")
        if first[seat]["sha256"] != second[seat]["sha256"]:
            raise ValueError(f"clock-match parts disagree on the {seat} executable SHA-256")
    evidence.mkdir()
    (evidence / "engines.json").write_text(json.dumps(first, indent=2) + "\n")
    return tool.join_matches(artifacts, evidence, openings, "success")


def run_clock():
    parser = argparse.ArgumentParser(description="Play or join the pinned real-clock match with a Blood candidate.")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--part", choices=(1, 2), type=int)
    mode.add_argument("--join", action="store_true")
    parser.add_argument("source", help="Blood candidate commit or directory containing the two parts")
    parser.add_argument("directory", type=Path, help="new directory for the evidence")
    args = parser.parse_args()
    if not args.join:
        measured = revision(args.source)
        require_candidate(measured)
    with pinned_tools() as source:
        tool = load_script(source / "strength/tools/check-clock-match", "pinned_clock_match")
        if tool.chess.__version__ != "1.11.2":
            raise ValueError("The pinned clock-match verifier requires chess==1.11.2")
        evidence = args.directory.resolve()
        openings = tool.OPENINGS.read_text().splitlines()
        if args.join:
            return join_clock(tool, Path(args.source).resolve(), evidence, openings)
        from clocked_sprt import fastchess_runner

        runner = fastchess_runner()
        evidence.mkdir()
        part = tool.match_parts()[args.part - 1] if args.part else tool.MatchPart(0, tool.GAME_COUNT, 0)
        play = play_clock(tool, runner, evidence, part, openings, measured)
        verified = tool.verify_match(evidence, part, openings, play)
        tool.write_summary(evidence, verified.summary)
        return 0 if verified.passed else 1


def run(command):
    try:
        return command()
    except (ImportError, OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"Refused: {error}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("Interrupted", file=sys.stderr)
        return 2
