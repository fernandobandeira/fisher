#!/usr/bin/env python3
"""Play two release builds of fisher against the same pinned Stockfish."""

import argparse
from collections import Counter
from datetime import datetime, timezone
from hashlib import sha256
import json
from math import sqrt
import os
from pathlib import Path
import platform
import re
import shutil
import signal
from statistics import mean, stdev
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic

sys.dont_write_bytecode = True

import chess

from clocked_sprt import (
    COMMENTS, ENDINGS, FASTCHESS_VERSION, MOVE_NUMBER, WHITE_POINTS, pgn_records, read_record, revision,
)


ROOT = Path(__file__).resolve().parents[2]
OPENINGS = ROOT / "strength/positions/openings.epd"
OPENINGS_SHA256 = "dda42a46ba7856b6c92f88681b84d3702c99de0defe05d43ef2c2c10a469ce95"
OPENING_COUNT = 200
BLOCK_SIZE = 20
STOCKFISH_ASSET = "stockfish-linux-x86-64-universal"
STOCKFISH_URL = f"https://github.com/official-stockfish/Stockfish/releases/download/sf_19/{STOCKFISH_ASSET}.tar.gz"
STOCKFISH_SHA256 = "9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f"
STOCKFISH_NAME = "Stockfish 19"
STOCKFISH = "stockfish-19"
STOCKFISH_OPTIONS = {"Threads": "1", "Hash": "16", "UCI_LimitStrength": "true", "UCI_Elo": "1800"}
CLOCK = "10+0.1"
CONCURRENCY = 2
MATE_REASONS = {"1-0": "White mates", "0-1": "Black mates"}
# Fastchess d7b47e8 checks these in order after giving checkmate precedence.
DRAW_REASONS = {
    "Draw by fifty moves rule": lambda board: board.halfmove_clock >= 100,
    "Draw by insufficient mating material": chess.Board.is_insufficient_material,
    "Draw by 3-fold repetition": lambda board: board.is_repetition(3),
    "Draw by stalemate": chess.Board.is_stalemate,
}
FORFEIT_REASONS = {
    "time forfeit": re.compile(r"(White|Black) loses on time(?: \(\d+ms overrun\))?"),
    "abandoned": re.compile(r"(White|Black)(?: disconnects|'s connection stalls)"),
    "illegal move": re.compile(r"(White|Black) makes an illegal move: (?P<move>\S+)"),
}
MOVETEXT_TOKEN = re.compile(rf"{COMMENTS.pattern}|[^\s{{}}]+|[{{}}]")


def sha256_file(path):
    digest = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def read_openings(path):
    data = path.read_bytes()
    if sha256(data).hexdigest() != OPENINGS_SHA256:
        raise ValueError("Unexpected opening file SHA-256")
    openings = data.decode("utf-8").splitlines()
    if len(openings) != OPENING_COUNT or len(set(openings)) != OPENING_COUNT:
        raise ValueError(f"Expected {OPENING_COUNT} distinct openings")
    return openings


def resolve_revisions(base, measured):
    base, measured = revision(base), revision(measured)
    if base == measured:
        raise ValueError("Base and measured must resolve to different commits")
    return base, measured


def install_stockfish(directory):
    archive = directory / f"{STOCKFISH_ASSET}.tar.gz"
    subprocess.run([
        "curl", "--fail", "--silent", "--show-error", "--location", "--connect-timeout", "15",
        "--max-time", "120", "--retry", "2", "-o", archive, STOCKFISH_URL,
    ], check=True)
    if sha256_file(archive) != STOCKFISH_SHA256:
        raise ValueError("Unexpected Stockfish archive SHA-256")
    member = Path("stockfish") / STOCKFISH_ASSET
    subprocess.run(["tar", "-xf", archive, member], cwd=directory, check=True)
    return directory / member


def stockfish_identity(transcript):
    lines = transcript.splitlines()
    names = [line.removeprefix("id name ") for line in lines if line.startswith("id name ")]
    if (names != [STOCKFISH_NAME] or "uciok" not in lines or "readyok" not in lines
            or lines.index("uciok") >= lines.index("readyok")):
        raise ValueError(f"Expected UCI identity {STOCKFISH_NAME!r}, uciok and readyok")
    for name, value in STOCKFISH_OPTIONS.items():
        if value == "true":
            supported = any(line.startswith(f"option name {name} type check ") for line in lines)
        else:
            declaration = re.search(rf"^option name {name} type spin .* min (\d+) max (\d+)$",
                                    transcript, re.MULTILINE)
            supported = declaration and int(declaration[1]) <= int(value) <= int(declaration[2])
        if not supported:
            raise ValueError(f"Stockfish did not advertise support for {name}={value}")
    if re.search(r"critical error|unknown (?:command|option)|no such option", transcript, re.IGNORECASE):
        raise ValueError("Stockfish rejected the UCI settings")
    return names[0]


def check_fastchess_version(version):
    if not FASTCHESS_VERSION.fullmatch(version):
        raise ValueError(f"Unexpected fastchess version {version!r}")


def build_fisher(commit, binary, log):
    import tomllib

    toolchain = subprocess.check_output(["git", "show", f"{commit}:rust-toolchain.toml"], cwd=ROOT, text=True)
    channel = tomllib.loads(toolchain)["toolchain"]["channel"]
    rustup = ["rustup", "run", channel]
    cargo_build = [*rustup, "cargo", "build", "--locked", "--release", "-p", "fisher"]
    with TemporaryDirectory(dir=binary.parent) as temporary, log.open("w", encoding="utf-8") as stream:
        source = Path(temporary)
        archive = source / "source.tar"
        target = source / "target"
        subprocess.run(["git", "archive", "-o", archive, commit], cwd=ROOT, check=True, stderr=stream)
        subprocess.run(["tar", "-xf", archive], cwd=source, check=True, stderr=stream)
        subprocess.run(["rustup", "toolchain", "install", channel, "--profile", "minimal", "--no-self-update"],
                       cwd=source, check=True, stdout=stream, stderr=subprocess.STDOUT)
        subprocess.run([*cargo_build, "--target-dir", target], cwd=source, check=True,
                       stdout=stream, stderr=subprocess.STDOUT)
        shutil.copy2(target / "release/fisher", binary)
        return {
            "rust_channel": channel,
            "rustc": subprocess.check_output([*rustup, "rustc", "--version", "--verbose"], cwd=source, text=True).strip(),
            "cargo": subprocess.check_output([*rustup, "cargo", "--version"], cwd=source, text=True).strip(),
            "build_command": cargo_build,
            "binary_sha256": sha256_file(binary),
        }


def schedule(opening_count, base, measured):
    return [
        (first, min(BLOCK_SIZE, opening_count - first + 1), (base, measured) if block % 2 == 0 else (measured, base))
        for block, first in enumerate(range(1, opening_count + 1, BLOCK_SIZE))
    ]


def write_json(path, data):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def play_block(fastchess, stockfish, engine, commit, openings, first, count, out):
    out.mkdir(parents=True)
    command = [
        fastchess,
        "-engine", f"cmd={engine}", f"name=fisher-{commit}",
        "-engine", f"cmd={stockfish}", f"name={STOCKFISH}",
        *(f"option.{name}={value}" for name, value in STOCKFISH_OPTIONS.items()),
        "-each", "proto=uci", f"tc={CLOCK}", "timemargin=0",
        "-openings", f"file={openings}", "format=epd", "order=sequential", f"start={first}",
        "-rounds", str(count), "-games", "2", "-concurrency", str(CONCURRENCY),
        "-pgnout", "file=games.pgn", "notation=uci", "append=false",
        "-recover", "-autosaveinterval", "0", "-ratinginterval", "0",
    ]
    write_json(out / "fastchess-command.json", list(map(str, command)))
    with (out / "fastchess.log").open("w", encoding="utf-8") as log:
        subprocess.run(command, cwd=out, check=True, stdout=log, stderr=subprocess.STDOUT)


def position_ending(board):
    if board.is_checkmate():
        result = "0-1" if board.turn == chess.WHITE else "1-0"
        return result, MATE_REASONS[result]
    for reason, applies in DRAW_REASONS.items():
        if applies(board):
            return "1/2-1/2", reason
    return None, None


def ending_reasons(comment):
    # The PGN writer joins analysis fields and the ending reason with ", ".
    for field in comment[1:-1].split(", "):
        reason = field.strip()
        if (reason in DRAW_REASONS or reason in MATE_REASONS.values()
                or any(pattern.fullmatch(reason) for pattern in FORFEIT_REASONS.values())):
            yield reason


def legal_uci(board, token):
    try:
        move = board.parse_uci(token)
    except ValueError:
        return None
    # python-chess also accepts null moves and normalizes some castle spellings.
    if move and move.uci() == token:
        return move
    return None


def replay_result(record, tags):
    ending = tags.get("Termination")
    result = tags["Result"]
    if ending not in ENDINGS or (ending != "normal" and result == "1/2-1/2"):
        raise ValueError(f"invalid termination {ending!r} for result {result}")
    # read_record checks the UCI syntax and ply count. Replay those same tokens
    # directly so blank lines cannot end replay before the recorded result.
    _, _, movetext = record.strip().partition("\n\n")
    tokens = MOVETEXT_TOKEN.findall(movetext)
    if not tokens or tokens.pop() != result:
        raise ValueError("PGN game has a missing or inconsistent result")
    board = chess.Board(tags["FEN"])
    reported_reason = None
    for token in tokens:
        if COMMENTS.fullmatch(token):
            for reason in ending_reasons(token):
                if reported_reason is not None:
                    raise ValueError("PGN game has multiple ending reasons")
                reported_reason = reason
        elif not MOVE_NUMBER.fullmatch(token):
            if reported_reason is not None or position_ending(board)[0] is not None:
                raise ValueError(f"continued play after a game ended: {token}")
            move = legal_uci(board, token)
            if move is None:
                raise ValueError(f"illegal move in PGN: {token}")
            board.push(move)

    terminal, position_reason = position_ending(board)
    if ending == "normal":
        if terminal != result:
            raise ValueError(f"final position does not support result {result}")
        if reported_reason is not None and reported_reason != position_reason:
            raise ValueError(f"ending reason disagrees with the final position: {reported_reason}")
    else:
        check_forfeit(reported_reason, board, ending, result, terminal)
    return WHITE_POINTS[result], ENDINGS[ending]


def check_forfeit(reported_reason, board, ending, result, terminal):
    loser = chess.BLACK if result == "1-0" else chess.WHITE
    if reported_reason is not None or board.move_stack or ending == "illegal move":
        reason = FORFEIT_REASONS[ending].fullmatch(reported_reason or "")
        if not reason or (reason[1] == "White") != loser:
            raise ValueError("termination disagrees with result or fastchess comment")
        if ending == "illegal move" and legal_uci(board, reason["move"]) is not None:
            raise ValueError(f"PGN reports a legal move as an illegal move: {reason['move']}")
    # Fastchess can award a loss on time while still writing the move received late.
    if ending == "time forfeit" and board.move_stack and loser != board.turn:
        return
    # A crash during engine setup can happen to either color before the first move.
    if terminal is not None or (loser != board.turn and (board.move_stack or ending != "abandoned")):
        raise ValueError("termination disagrees with result or final position")


def read_games(stream, openings, first, commit):
    games = {}
    engine = f"fisher-{commit}"
    rounds = {str(index + 1): (first + index, fen) for index, fen in enumerate(openings)}
    for record in pgn_records(stream):
        tags = read_record(record)
        round_number = tags.get("Round")
        if round_number not in rounds:
            raise ValueError(f"unexpected round {round_number!r} in block starting at {first}")
        opening, fen = rounds[round_number]
        if tags.get("FEN") != fen or tags.get("SetUp") != "1":
            raise ValueError(f"Opening {opening}: unexpected opening FEN or setup")
        white, black = tags.get("White"), tags.get("Black")
        if (white, black) not in ((engine, STOCKFISH), (STOCKFISH, engine)):
            raise ValueError(f"Opening {opening}: unexpected engines {white!r}, {black!r}")
        fisher_white = white == engine
        key = opening, fisher_white
        if key in games:
            raise ValueError(f"Opening {opening}: duplicate game with White {white}")
        if tags.get("TimeControl") != CLOCK or {"WhiteTimeControl", "BlackTimeControl"} & tags.keys():
            raise ValueError(f"Opening {opening}: unexpected time control")
        try:
            points, ending = replay_result(record, tags)
        except ValueError as error:
            raise ValueError(f"Opening {opening}, {white} as White: {error}") from error
        games[key] = (points if fisher_white else 2 - points, ending)

    for opening in range(first, first + len(openings)):
        for color, name in ((chess.WHITE, "White"), (chess.BLACK, "Black")):
            if (opening, color) not in games:
                raise ValueError(f"Missing game at opening {opening} with {engine} as {name}")
    return games


def opening_scores(games):
    return {opening: (points + games[opening, chess.BLACK][0]) / 4
            for (opening, color), (points, _) in games.items() if color == chess.WHITE}


def standard_error(values):
    return stdev(values) / sqrt(len(values)) if len(values) > 1 else None


def score(games):
    counts = Counter(points for points, _ in games.values())
    endings = {}
    for points, cause in games.values():
        if cause != "normal":
            loser = "fisher" if points == 0 else "Stockfish"
            by_cause = endings.setdefault(loser, Counter())
            by_cause[cause] += 1
    scores = list(opening_scores(games).values())
    return {
        "games": len(games), "pairs": len(scores), "wins": counts[2], "draws": counts[1], "losses": counts[0],
        "points": counts[2] + counts[1] / 2, "score": mean(scores), "standard_error": standard_error(scores),
        "abnormal_endings": endings,
    }


def compare(base, measured):
    base, measured = opening_scores(base), opening_scores(measured)
    if base.keys() != measured.keys():
        raise ValueError("Both builds must finish the same opening pairs")
    differences = [100 * (measured[opening] - base[opening]) for opening in base]
    base_score = mean(base.values())
    return {
        "difference_percentage_points": mean(differences),
        "standard_error_percentage_points": standard_error(differences),
        "score_ratio": mean(measured.values()) / base_score if base_score else None,
    }


def format_summary(base, measured, results):
    lines = ["# Outside match against Stockfish 19", "",
             f"Stockfish used UCI_Elo {STOCKFISH_OPTIONS['UCI_Elo']}. Both engines played at {CLOCK}.", "",
             "| Revision | Games | Opening pairs | Won | Drawn | Lost | Points | Score | Standard error | Abnormal endings |",
             "|---|---|---|---|---|---|---|---|---|---|"]
    for label, commit in (("base", base), ("measured", measured)):
        row = results[label]
        endings = [f"{engine}: {count} {cause}" for engine, causes in sorted(row["abnormal_endings"].items())
                   for cause, count in sorted(causes.items())]
        error = row["standard_error"]
        lines.append(
            f"| {label.title()} `{commit}` | {row['games']} | {row['pairs']} | {row['wins']} | {row['draws']} | "
            f"{row['losses']} | {row['points']:g} | {row['score']:.2%} | "
            f"{f'{100 * error:.2f} pp' if error is not None else 'unavailable'} | {', '.join(endings) or '0'} |"
        )
    comparison = results["comparison"]
    error = comparison["standard_error_percentage_points"]
    ratio = comparison["score_ratio"]
    lines += ["", f"Measured minus base: {comparison['difference_percentage_points']:+.2f} percentage points.",
              f"Paired standard error: {f'{error:.2f} percentage points' if error is not None else 'unavailable'}.",
              f"Measured/base score ratio: {f'{ratio:.4f}' if ratio is not None else 'unavailable (base scored zero)'}.",
              "", "Standard errors use opening pairs as observations."]
    return "\n".join(lines) + "\n"


def run_matches(fastchess, stockfish, engines, opening_file, openings, blocks, out, manifest):
    games = {commit: {} for commit in engines}
    for first, count, order in blocks:
        for commit in order:
            directory = out / f"openings-{first:03d}-{first + count - 1:03d}" / commit
            attempt = {"first": first, "count": count, "revision": commit, "status": "playing",
                       "load_before": os.getloadavg()}
            manifest["matches"].append(attempt)
            write_json(out / "manifest.json", manifest)
            print(f"Playing {commit} on openings {first}–{first + count - 1}", flush=True)
            start = monotonic()
            try:
                play_block(fastchess, stockfish, engines[commit], commit, opening_file, first, count, directory)
                with (directory / "games.pgn").open(encoding="utf-8") as stream:
                    games[commit].update(read_games(stream, openings[first - 1:first + count - 1], first, commit))
                attempt["status"] = "complete"
            finally:
                if attempt["status"] == "playing":
                    attempt["status"] = "failed"
                attempt["elapsed_seconds"] = round(monotonic() - start, 3)
                attempt["load_after"] = os.getloadavg()
                write_json(out / "manifest.json", manifest)
    return games


def run(base_ref, measured_ref, out, tools, manifest):
    base, measured = resolve_revisions(base_ref, measured_ref)
    manifest["revisions"] = {"base": base, "measured": measured}
    openings = read_openings(OPENINGS)
    opening_file = out / OPENINGS.name
    opening_file.write_bytes(("\n".join(openings) + "\n").encode("utf-8"))
    blocks = schedule(len(openings), base, measured)
    manifest["opening_sha256"] = OPENINGS_SHA256
    manifest["schedule"] = [{"first": first, "count": count, "order": order} for first, count, order in blocks]
    manifest["runner"]["cpu"] = json.loads(subprocess.check_output(["lscpu", "--json"], text=True))
    write_json(out / "manifest.json", manifest)

    stockfish = install_stockfish(tools)
    uci = "uci\n" + "".join(f"setoption name {name} value {value}\n" for name, value in STOCKFISH_OPTIONS.items())
    with (out / "stockfish-uci.log").open("w+", encoding="utf-8") as log:
        subprocess.run([stockfish], input=uci + "isready\nquit\n", text=True, check=True, timeout=30,
                       stdout=log, stderr=subprocess.STDOUT)
        log.seek(0)
        identity = stockfish_identity(log.read())
    manifest["stockfish"].update(uci_identity=identity, binary_sha256=sha256_file(stockfish))

    fastchess = tools / "fastchess"
    with (out / "fastchess-install.log").open("w", encoding="utf-8") as log:
        subprocess.run([ROOT / "strength/tools/install-fastchess", fastchess], check=True, stdout=log, stderr=subprocess.STDOUT)
    version = subprocess.check_output([fastchess, "--version"], text=True).strip()
    check_fastchess_version(version)
    manifest["fastchess"] = {"version": version, "binary_sha256": sha256_file(fastchess)}
    write_json(out / "manifest.json", manifest)

    engines = {commit: tools / commit for commit in (base, measured)}
    for commit, binary in engines.items():
        manifest["builds"][commit] = build_fisher(commit, binary, out / f"build-{commit}.log")
        write_json(out / "manifest.json", manifest)
    games = run_matches(fastchess, stockfish, engines, opening_file, openings, blocks, out, manifest)
    results = {"base": score(games[base]), "measured": score(games[measured]),
               "comparison": compare(games[base], games[measured])}
    (out / "summary.md").write_text(format_summary(base, measured, results), encoding="utf-8")
    manifest["results"] = results


def interrupted(signum, _frame):
    raise KeyboardInterrupt(f"received {signal.Signals(signum).name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base")
    parser.add_argument("measured")
    parser.add_argument("directory", type=Path, help="new directory for match evidence")
    args = parser.parse_args()
    out = args.directory.resolve()
    out.mkdir()
    start = monotonic()
    run_url = None
    if os.environ.get("GITHUB_RUN_ID"):
        run_url = f"{os.environ['GITHUB_SERVER_URL']}/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{os.environ['GITHUB_RUN_ID']}"
    manifest = {
        "status": "incomplete", "started_at": datetime.now(timezone.utc).isoformat(), "run_url": run_url,
        "run_attempt": os.environ.get("GITHUB_RUN_ATTEMPT"),
        "workflow_revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "requested_revisions": {"base": args.base, "measured": args.measured},
        "runner": {"platform": platform.platform(), "cpu_count": os.cpu_count(), "load_before": os.getloadavg(),
                   "image": os.environ.get("ImageOS"), "image_version": os.environ.get("ImageVersion")},
        "settings": {"clock": CLOCK, "clock_margin_ms": 0, "concurrency": CONCURRENCY,
                     "adjudication": False, "resignation": False},
        "stockfish": {"url": STOCKFISH_URL, "expected_archive_sha256": STOCKFISH_SHA256, "uci_options": STOCKFISH_OPTIONS},
        "builds": {}, "matches": [],
    }
    write_json(out / "manifest.json", manifest)
    signal.signal(signal.SIGTERM, interrupted)
    try:
        if (platform.system(), platform.machine()) != ("Linux", "x86_64"):
            raise ValueError("outside matches require Linux x86-64")
        with TemporaryDirectory(dir=out.parent) as temporary:
            run(args.base, args.measured, out, Path(temporary), manifest)
        manifest["status"] = "complete"
    except (OSError, ValueError, KeyError, subprocess.SubprocessError, KeyboardInterrupt) as error:
        manifest.update(status="failed", failure=str(error) or type(error).__name__)
        print(f"Outside match failed: {manifest['failure']}", file=sys.stderr)
        return 1
    finally:
        manifest["elapsed_seconds"] = round(monotonic() - start, 3)
        manifest["runner"]["load_after"] = os.getloadavg()
        write_json(out / "manifest.json", manifest)
    return 0


if __name__ == "__main__":
    sys.exit(main())
