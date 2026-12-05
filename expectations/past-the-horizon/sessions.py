"""Find the literal searched values of UCI sessions that change past the horizon.

Written by fisher-esh.3 on 2026-12-01, by an author who implements none of
fisher-esh.5 or fisher-esh.6, to restage the sessions of expectations/uci/
(expectations/past-the-horizon/README.md, "Restaged sessions"). Usage, from
expectations/uci/, with python-chess 1.11.2:

    python3 -I ../past-the-horizon/sessions.py ../searchmoves <session.uci>...
    python3 -I ../past-the-horizon/sessions.py ../searchmoves --write=<dir> <session.uci>...
    python3 -I ../past-the-horizon/sessions.py ../searchmoves --rust=<script> <session.uci>...

For every go of a session it follows the position the way the transcript
runner does, closely enough for these sessions, and for every searched info
record with a literal score, node total or principal variation, and every
literal bestmove, it compares two forms of the plain minimax of
../searchmoves/reference.py, both with the draws by rule of D119: the
horizon scored by material, as today's search does, and the horizon looked
past (--past-the-horizon). It prints "same" or "CHANGE" with the new value;
"OFF-MISMATCH" means its own position tracking disagrees with the session,
and every such line was settled by hand. A node total stays literal only
where no position at the horizon of any depth up to the record's has a
capture, a promotion to a queen or a check, or no legal move (D145); a
principal variation only where one variation reaches the score; a bestmove
only where one root move does, and its ponder move only where every
variation of it shares the second move. --write=<dir> writes each changed
session there with those values; the restaged sessions then got their
comments, and the hand fixes the README lists.

The walk past the horizon remembers what it found at a position, its
history since the last capture or pawn move, and the ply, so that the
capture trees of a position reached again are not walked again; it returns
what reference.py returns. A position with many pieces is still too slow for
a walk without cutoffs (D152). --rust=<script> asks the reference in the
tests of search instead, with cutoffs past the horizon, through a script
that runs `cargo test --release -p search --lib
tests::past_the_horizon::print::the_reference_for_a_root -- --ignored --exact
--nocapture` with PRINT_FEN, PRINT_MOVES, PRINT_DEPTHS and, for the horizon
scored by material, PRINT_MATERIAL set, and prints the lines that start with
PRINT without that word. It gives one variation per root move, so every
changed principal variation reads {pv} and no ponder move is kept.

--evaluation=tables (fisher-b2e.2, 2026-12-05) passes the switch of the same
name to the reference: both forms then score by PeSTO's evaluation where they
scored by material. Given with --rust it stops the run with a message: the
Rust reference shares fisher's own evaluation (D35), the material count until
fisher-b2e.4.

Under --evaluation=tables it also checks every session before writing any
(preflight): it refuses, naming the file, line and reason, a session with
Syzygy commands or records, a command sent or rejected while a search runs,
a command after unknown words, or a literal record its parser does not read;
and a session whose literal values the reference does not reproduce when
scored by material, which the material run settled by hand. Material output
is unchanged.
"""

import re
import sys

sys.path.insert(0, sys.argv[1])
import chess  # noqa: E402
import reference as R  # noqa: E402

# Memo for the walk past the horizon: the result depends on the position, the
# positions since the last irreversible move (repetitions), and the ply (mate
# distance, deepest ply). It returns what the walk would, and raises DEEPEST
# as the walk would have.
_ORIGINAL = R.past_the_horizon
_MEMO = {}


def _memo_past_the_horizon(board, ply):
    history = tuple(board.move_stack[-board.halfmove_clock:]) if board.halfmove_clock else ()
    key = (R.EVALUATION, board.fen(), history, ply)
    if key not in _MEMO:
        before = R.DEEPEST[0]
        R.DEEPEST[0] = 0
        result = _ORIGINAL(board, ply)
        reached = R.DEEPEST[0]
        R.DEEPEST[0] = max(before, reached)
        _MEMO[key] = (result, reached)
        return result
    result, reached = _MEMO[key]
    R.DEEPEST[0] = max(R.DEEPEST[0], reached)
    return result


R.past_the_horizon = _memo_past_the_horizon

INFO = re.compile(
    r"^(?P<rep><\*?) info depth (?P<depth>\S+) multipv (?P<multipv>\d+) score (?P<score>cp \S+|mate \S+|\{score\}) "
    r"nodes (?P<nodes>\S+) nps \S+ time \S+ pv (?P<pv>.+)$"
)
BEST = re.compile(r"^< bestmove (?P<move>\S+)(?: ponder (?P<ponder>\S+))?$")


def decode(text):
    text = text.replace("\\t", "\t").replace("\\r", "\r")
    text = re.sub(r"\\x([0-9a-fA-F]{2})", lambda m: chr(int(m.group(1), 16)), text)
    return text


def tokens(text):
    return re.split(r"[ \t\x0b\x0c]+", text.strip())


def set_position(words, board):
    try:
        if not words:
            return None
        if words[0] == "startpos":
            new = chess.Board()
            rest = words[1:]
        elif words[0] == "fen":
            fields = []
            rest = words[1:]
            while rest and rest[0] != "moves" and len(fields) < 6:
                fields.append(rest[0])
                rest = rest[1:]
            while rest and rest[0] != "moves":
                rest = rest[1:]
            defaults = ["-", "-", "0", "1"]
            while len(fields) < 6 and len(fields) >= 2:
                fields.append(defaults[len(fields) - 2])
            new = chess.Board(" ".join(fields))
            if not new.is_valid() or excess_material(new):
                return None
        else:
            return None
        if rest and rest[0].lower() == "moves":
            for text in rest[1:]:
                move = chess.Move.from_uci(text.lower())
                if move not in new.legal_moves:
                    return None
                new.push(move)
        return new
    except Exception:
        return None


class Search:
    def __init__(self, board, multipv, go, line):
        self.board = board.copy(stack=True)
        self.multipv = multipv
        self.go = go
        self.line = line
        self.records = []  # (line_no, text, match)


def parse(path):
    board = chess.Board()
    multipv = 1
    searches = []
    current = None
    for number, raw in enumerate(open(path, encoding="utf-8").read().split("\n"), 1):
        if raw.startswith("> ") or raw.startswith(">CR "):
            text = decode(raw.split(" ", 1)[1])
            for command in re.split(r"\r\n|\r|\n", text):
                words = tokens(command)
                if not words or not words[0]:
                    continue
                if words[0] == "position":
                    new = set_position(words[1:], board)
                    if new is not None:
                        board = new
                elif words[0] == "setoption" and len(words) >= 5 and words[2] == "MultiPV" and words[3] == "value":
                    try:
                        value = int(words[4])
                        if 1 <= value <= 255:
                            multipv = value
                    except ValueError:
                        pass
                elif words[0] == "go":
                    current = Search(board, multipv, words[1:], number)
                    searches.append(current)
        elif raw.startswith("<"):
            info = INFO.match(raw)
            best = BEST.match(raw)
            if current is not None and (info or best):
                current.records.append((number, raw, info, best))
    return searches


def _stop_at_the_horizon(board, ply):
    """Today's rule 3: the horizon by material, legal moves unasked (by
    PeSTO's evaluation under --evaluation=tables)."""
    return R.evaluation(board), [[]], 0


def walk(board, depth, on, eligible=None):
    """Every root move: (move, score, pvs), exhaustive nodes.

    Both forms keep the draws by rule of D119 (the switch turns them on);
    the form that is off scores the horizon by material, as today's search.
    """
    R.PAST_THE_HORIZON = True
    R.past_the_horizon = _memo_past_the_horizon if on else _stop_at_the_horizon
    R.DEEPEST[0] = 0
    results, nodes = R.root(board, depth, eligible)
    R.past_the_horizon = _memo_past_the_horizon
    return results, nodes


RUST = None  # the script that asks the reference in the tests of search


def rust_walk(board, depth, on, eligible=None):
    """The reference in the tests of search, with cutoffs past the horizon
    (D152) when on, and the horizon by material when off. One variation per
    root move: the first in legal order that reaches its score."""
    import subprocess
    root = board.root()
    moves = " ".join(m.uci() for m in board.move_stack) or "-"
    out = subprocess.run([RUST, root.fen(), moves, str(depth), "" if on else "material"],
                         capture_output=True, text=True).stdout.splitlines()
    results = []
    nodes = 0
    for line in out:
        if line.startswith("depth "):
            nodes = int(line.split(" nodes ")[1].split()[0])
            continue
        parts = line.split()
        move = chess.Move.from_uci(parts[0])
        if eligible and move not in eligible:
            continue
        text = " ".join(parts[1:3])
        value = int(parts[2])
        if parts[1] == "mate":
            value = (R.MATE - (2 * value - 1)) if value > 0 else -(R.MATE + 2 * value)
        pv = [chess.Move.from_uci(t) for t in parts[4:]]
        results.append((value, move, [pv]))
    # In legal order, as R.root returns them.
    order = {m: i for i, m in enumerate(board.legal_moves)}
    results.sort(key=lambda r: order[r[1]])
    return results, nodes


def excess_material(board):
    """fisher-qy2: more pieces than promotions could give."""
    for color in (chess.WHITE, chess.BLACK):
        pawns = len(board.pieces(chess.PAWN, color))
        extra = sum(max(0, len(board.pieces(t, color)) - n) for t, n in
                    ((chess.QUEEN, 1), (chess.ROOK, 2), (chess.BISHOP, 2), (chess.KNIGHT, 2)))
        if pawns > 8 or pawns + extra > 8:
            return True
    return False


HORIZON_QUIET = {}


def horizon_quiet(board, depth):
    """D145: no position at the horizon (not drawn) is in check, has no legal
    move, or has a move of the Capture group, in the tree of every move."""
    key = (board.fen(), tuple(board.move_stack), depth)
    if key in HORIZON_QUIET:
        return HORIZON_QUIET[key]

    def visit(remaining, ply):
        if ply > 0 and R.drawn_by_rule(board):
            return True
        moves = list(board.legal_moves)
        if remaining == 0:
            if board.is_check() or not moves:
                return False
            return not any(R.in_capture_group(board, m) for m in moves)
        for move in moves:
            board.push(move)
            ok = visit(remaining - 1, ply + 1)
            board.pop()
            if not ok:
                return False
        return True

    result = visit(depth, 0) if list(board.legal_moves) else True
    HORIZON_QUIET[key] = result
    return result


def ordered(results):
    # Best first; equal scores keep legal order (sorted is stable).
    return sorted(results, key=lambda r: -r[0])


def describe(results, k):
    if k > len(results):
        return None
    score, move, pvs = ordered(results)[k - 1]
    return R.uci_score(score), move.uci(), [" ".join(m.uci() for m in pv) for pv in pvs]


UCI_COMMANDS = {"uci", "debug", "isready", "setoption", "register", "ucinewgame",
                "position", "go", "stop", "ponderhit", "quit"}
LITERAL_RECORD = re.compile(r"^<\*? .*\bscore (cp|mate) -?\d+|^< bestmove [a-h1-8]{4}")
# A root with no legal move: checkmate or stalemate, which no evaluation changes.
TERMINAL_RECORD = re.compile(r"^< info depth 0 score (mate 0|cp 0)$")


def static_refusals(path):
    """The reasons this driver cannot score `path` under --evaluation=tables,
    found by reading it: what its parser and position tracking do not model."""
    reasons = []
    searching = False
    in_search = False
    for number, raw in enumerate(open(path, encoding="utf-8").read().split("\n"), 1):
        where = f"{path}:{number}"
        if raw.startswith("> ") or raw.startswith(">CR "):
            text = decode(raw.split(" ", 1)[1])
            if "syzygy" in text.lower():
                reasons.append(f"{where}: a Syzygy option; the reference here probes no table")
            for command in re.split(r"\r\n|\r|\n", text):
                words = tokens(command)
                if not words or not words[0]:
                    continue
                if words[0] not in UCI_COMMANDS and any(w in UCI_COMMANDS for w in words[1:]):
                    reasons.append(f"{where}: a command after unknown words ({command.strip()!r}); "
                                   "the parser reads only a command in first place")
                if words[0] == "go":
                    if searching:
                        reasons.append(f"{where}: go sent while a search runs (busy state)")
                    searching = in_search = True
                elif words[0] in ("position", "setoption", "ucinewgame") and searching:
                    reasons.append(f"{where}: {words[0]} sent while a search runs (busy state); "
                                   "the parser would adopt it")
        elif raw.startswith("<"):
            if "waiting for stop" in raw:
                reasons.append(f"{where}: a command rejected while searching")
            if "tbhits" in raw or raw.startswith("< info string Found"):
                reasons.append(f"{where}: a Syzygy record; the reference here probes no table")
            if LITERAL_RECORD.search(raw) and not TERMINAL_RECORD.match(raw):
                if not (INFO.match(raw) or BEST.match(raw)):
                    reasons.append(f"{where}: a literal record the parser does not read")
                elif not in_search:
                    reasons.append(f"{where}: a literal record outside any search")
            if raw.startswith("< bestmove"):
                searching = False
    return reasons


def preflight(paths):
    """Under --evaluation=tables (fisher-b2e.2), stop before anything is
    written unless every session can be scored correctly: none of the cases
    static_refusals finds, and, scored by material, the reference here must
    reproduce every literal value the session holds now, with nothing left to
    review by hand. A session that fails is a limit of this driver, which the
    material run met with fixes by hand; fisher-b2e.3 restages it otherwise."""
    reasons = []
    for path in paths:
        reasons += static_refusals(path)
    if not reasons:
        chosen = R.EVALUATION
        R.EVALUATION = "material"
        disagreements = []
        try:
            run(paths, None, report=False, disagreements=disagreements)
        finally:
            R.EVALUATION = chosen
        reasons += [f"{path}:{number}: scored by material, the driver gives {note}, "
                    "not the session's value" if "->" in note else
                    f"{path}:{number}: {note}, which the driver leaves to a hand review"
                    for path, number, note in disagreements]
    if reasons:
        raise SystemExit(
            f"--evaluation={R.EVALUATION}: nothing written; this driver cannot score:\n  "
            + "\n  ".join(reasons))


def main():
    global RUST
    paths = sys.argv[2:]
    write = None
    while paths and paths[0].startswith("--"):
        if paths[0].startswith("--rust="):
            RUST = paths[0][len("--rust="):]
        elif paths[0].startswith("--write="):
            write = paths[0][len("--write="):]
        elif paths[0].startswith("--evaluation="):
            R.evaluation_switch(paths[:1])
        paths = paths[1:]
    if RUST and R.EVALUATION != "material":
        raise SystemExit(
            "--rust asks the Rust reference, which scores by fisher's own evaluation "
            f"(material until fisher-b2e.4), not by --evaluation={R.EVALUATION}"
        )
    if R.EVALUATION != "material":
        preflight(paths)
    run(paths, write)


def run(paths, write, report=True, disagreements=None):
    """Examine each session, print what changes, and with `write` write the
    changed sessions. Without `report` nothing is printed or written, and
    every record the selected reference does not reproduce is appended to
    `disagreements` as (path, line, reason)."""
    say = print if report else (lambda *args, **kwargs: None)
    disagreements = [] if disagreements is None else disagreements
    for path in paths:
        replacements = {}
        searches = parse(path)
        for search in searches:
            literal = []
            for number, raw, info, best in search.records:
                if info:
                    depth = info.group("depth")
                    if depth == "{depth}":
                        if info.group("score") != "{score}" or info.group("pv") != "{pv}" or info.group("nodes") != "{nodes}":
                            literal.append((number, raw, "REPEATED-LITERAL"))
                        continue
                    if info.group("score") != "{score}" or info.group("pv") != "{pv}" or info.group("nodes") != "{nodes}":
                        literal.append((number, raw, info))
                elif best and best.group("move") not in ("{legal}",):
                    literal.append((number, raw, best))
            if not literal:
                continue
            eligible = None
            if "searchmoves" in search.go:
                listed = []
                for word in search.go[search.go.index("searchmoves") + 1:]:
                    try:
                        move = chess.Move.from_uci(word)
                    except ValueError:
                        break
                    if move in search.board.legal_moves:
                        listed.append(move)
                eligible = set(listed) or None
            say(f"## {path}:{search.line} go {' '.join(search.go)} | {search.board.fen()} | moves {len(search.board.move_stack)} | multipv {search.multipv}")
            cache = {}
            last_depth = None
            for number, raw, what in literal:
                if what == "REPEATED-LITERAL":
                    say(f"  {number}: REVIEW repeated literal: {raw}")
                    disagreements.append((path, number, "a repeated record with a literal value"))
                    continue
                if isinstance(what, re.Match) and "depth" in what.re.groupindex:
                    depth = int(what.group("depth"))
                    last_depth = depth
                    k = int(what.group("multipv"))
                    if not list(search.board.legal_moves):
                        continue
                    for on in (False, True) if depth <= 3 or RUST else (True,):
                        if (depth, on) not in cache:
                            cache[(depth, on)] = (rust_walk if RUST else walk)(search.board, depth, on, eligible)
                    off = describe(cache[(depth, False)][0], k) if depth <= 3 or RUST else None
                    new = describe(cache[(depth, True)][0], k)
                    notes = []
                    score = what.group("score")
                    if score != "{score}":
                        if off and score != off[0]:
                            notes.append(f"OFF-MISMATCH score {off[0]}")
                        if new and score != new[0]:
                            notes.append(f"SCORE {score} -> {new[0]}")
                    pv = what.group("pv")
                    if pv != "{pv}":
                        if off and pv not in off[2]:
                            notes.append(f"OFF-MISMATCH pv {off[2]}")
                        if new and new[2] != [pv]:
                            notes.append(f"PV {pv} -> {new[2]}")
                    nodes = what.group("nodes")
                    if nodes != "{nodes}":
                        quiet = all(horizon_quiet(search.board, d) for d in range(1, depth + 1))
                        if not quiet:
                            notes.append(f"NODES {nodes} -> {{nodes}} (D145)")
                    say(f"  {number}: {'CHANGE ' if notes else 'same   '}{raw[:110]}{' :: ' + '; '.join(notes) if notes else ''}")
                    disagreements.extend((path, number, note) for note in notes
                                         if not note.startswith("OFF-MISMATCH"))
                    if notes and new:
                        line = raw
                        if score != "{score}":
                            line = line.replace(f" score {score} ", f" score {new[0]} ", 1)
                        if nodes != "{nodes}" and not quiet:
                            line = line.replace(f" nodes {nodes} ", " nodes {nodes} ", 1)
                        if pv != "{pv}":
                            unique = len(new[2]) == 1 and not RUST
                            line = line[: line.rindex(" pv ")] + " pv " + (new[2][0] if unique else "{pv}")
                        replacements[number] = line
                else:
                    move = what.group("move")
                    ponder = what.group("ponder")
                    if last_depth is None or move == "0000" or not list(search.board.legal_moves):
                        say(f"  {number}: REVIEW bestmove without literal depth: {raw}")
                        legal = [m.uci() for m in search.board.legal_moves]
                        # No legal move (0000), or the only one: no evaluation changes it.
                        if not (move == "0000" and not legal) and legal != [move.lower()]:
                            disagreements.append((path, number, "a bestmove with no literal depth before it"))
                        continue
                    depth = last_depth
                    if (depth, True) not in cache:
                        cache[(depth, True)] = (rust_walk if RUST else walk)(search.board, depth, True, eligible)
                    new = ordered(cache[(depth, True)][0])
                    best_score = new[0][0]
                    best_moves = [m.uci() for s, m, _ in new if s == best_score]
                    notes = []
                    if best_moves != [move]:
                        notes.append(f"BEST {move} -> {best_moves}")
                    if ponder:
                        seconds = {pv.split()[1] if len(pv.split()) > 1 else None for s, m, pvs in new if m.uci() == move for pv in [" ".join(x.uci() for x in p) for p in pvs]}
                        if seconds != {ponder}:
                            notes.append(f"PONDER {ponder} -> {seconds}")
                    say(f"  {number}: {'CHANGE ' if notes else 'same   '}{raw}{' :: ' + '; '.join(notes) if notes else ''} (depth {depth})")
                    disagreements.extend((path, number, note) for note in notes)
                    if notes:
                        if len(best_moves) == 1:
                            line = f"< bestmove {best_moves[0]}"
                            if ponder and not RUST and len(seconds_of := {pv.split()[1] if len(pv.split()) > 1 else None for s2, m2, pvs in new if m2.uci() == best_moves[0] for pv in [" ".join(x.uci() for x in pp) for pp in pvs]}) == 1 and None not in seconds_of:
                                line += f" ponder {next(iter(seconds_of))}"
                        else:
                            line = "< bestmove {legal}"
                        replacements[number] = line
            sys.stdout.flush()
        if write and replacements and report:
            import os
            lines = open(path, encoding="utf-8").read().split("\n")
            for number, line in replacements.items():
                print(f"REPLACE\t{path}\t{number}\t{lines[number - 1]}\t{line}")
                lines[number - 1] = line
            target = os.path.join(write, path)
            os.makedirs(os.path.dirname(target), exist_ok=True)
            open(target, "w", encoding="utf-8").write("\n".join(lines))


if __name__ == "__main__":
    main()
