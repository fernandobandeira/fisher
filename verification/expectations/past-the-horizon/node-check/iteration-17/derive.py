"""Derive the successor variations of the node check for iteration 17.

Written on 2026-12-17 for fisher-d4k.1.2 by an author who writes no search
code, no reference in Rust and no check in Rust. It uses python-chess 1.11.2,
the exchange rule staged by fisher-qda.1 and the rules quoted in README.md.
Nothing came from fisher: no crate, no test, no output of a search, no
prototype.

    uv run --no-project --with chess==1.11.2 python -I -B verification/expectations/past-the-horizon/node-check/iteration-17/derive.py --check

--check derives every file again and fails unless the bytes on disk are the
same. --write replaces the files. --assemble <new directory> copies the whole
successor corpus there, the files of files.tsv from both directories.

The walk is this script's own. Only the checks that the files reused from the
directory above still hold call that directory's derive.py, with the
variations derived here.
"""

import hashlib
import importlib.util
import sys
from collections import Counter
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
PARENT = HERE.parent
EXCHANGE = HERE.parents[2] / "static-exchange-evaluation/exchange.py"

# The inputs, as they stand at 9451cc000d6624521a4839b251dd3fcc3e5ae15a.
INPUTS = {
    EXCHANGE: "3a40b90fd854a90630603f11185f9c28decab82d36f20bc9c9ccb57b717fc996",
    PARENT / "derive.py": "b5e453caf55371098eb752b3a40ded2c1b623dfdd93fafed67a7b2f86400fb1a",
    PARENT / "SHA256SUMS": "0760a7d3fa892532102a9528ed47c3b2fa6139c1559738e1b3c786298041ab0c",
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def module(name, path):
    """The script at `path`, loaded only when its bytes are the stated ones."""
    assert digest(path.read_bytes()) == INPUTS[path], path
    spec = importlib.util.spec_from_file_location(name, path)
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


exchange = module("exchange", EXCHANGE)

# What is played below the position a variation reaches. All but EVERY_LOSES
# are the values of the directory above, with the same meaning.
MOVES = "moves"
ONLY_QUIET = "only-quiet-moves"
EVERY_LOSES = "every-capture-loses"
CHECKMATE = "checkmate"
STALEMATE = "stalemate"
THIRD = "third-occurrence"
CLOCK = "halfmove-clock"
MATERIAL = "insufficient-material"
SECOND = "second-occurrence"
BELOW = [MOVES, ONLY_QUIET, EVERY_LOSES, CHECKMATE, STALEMATE, THIRD, CLOCK, MATERIAL, SECOND]

LOSING = "a-losing-capture-past-the-horizon"
QUIET = "a-quiet-move-past-the-horizon"
IN_CHECK = "every-legal-move-in-check"
EQUAL = "an-equal-capture"
WINNING = "a-winning-capture"


def rows(path):
    return [line.split("\t") for line in path.read_text().splitlines()
            if not line.startswith("#")]


def selective(board, ply, depth):
    """At the horizon or past it, with the side to move not in check."""
    return ply >= depth and not board.is_check()


def eligible(board, move):
    """Past the horizon and out of check: a capture that does not lose, or a
    promotion to a queen that takes nothing (D198)."""
    if board.is_capture(move):
        return exchange.value(board, move) >= 0
    return move.promotion == chess.QUEEN


def after_the_last_move(board, seen, root):
    """The draw that ends the variation here, in the order of the directory
    above, or None. `seen` lists the positions from the FEN on, without
    clocks, and seen[root] is the root."""
    if seen.count(seen[-1]) >= 3:
        return THIRD
    if board.halfmove_clock >= 100 and not board.is_checkmate():
        return CLOCK
    if board.is_insufficient_material():
        return MATERIAL
    if seen[-1] in seen[root + 1:-1]:
        return SECOND
    return None


def nothing_played(board):
    """Why no move is played below a position that is not drawn."""
    legal = list(board.legal_moves)
    if not legal:
        return CHECKMATE if board.is_check() else STALEMATE
    assert not board.is_check()
    return EVERY_LOSES if any(board.is_capture(move) for move in legal) else ONLY_QUIET


def walk(board, seen, root, depth, variation, found):
    """Records every variation below `variation` with what is played below it
    and the FEN it reaches. Returns whether a move was played."""
    ply = len(variation)
    moves = list(board.legal_moves)
    if selective(board, ply, depth):
        moves = [move for move in moves if eligible(board, move)]
    for move in moves:
        board.push(move)
        seen.append(board.epd())
        longer = variation + (move.uci(),)
        below = after_the_last_move(board, seen, root)
        if below is None:
            below = MOVES if walk(board, seen, root, depth, longer, found) else nothing_played(board)
        found.append((longer, below, board.fen()))
        seen.pop()
        board.pop()
    return bool(moves)


def at_the_root(fen, earlier):
    board = chess.Board(fen)
    assert board.is_valid(), fen
    seen = [board.epd()]
    for move in [] if earlier == "-" else earlier.split():
        board.push_uci(move)
        seen.append(board.epd())
    return board, seen


def variations(fen, earlier, depth):
    board, seen = at_the_root(fen, earlier)
    found = []
    walk(board, seen, len(seen) - 1, depth, (), found)
    return sorted(found)


def header(*lines):
    return "".join(f"# {line}\n" for line in (
        "Staged on 2026-12-17 for fisher-d4k.1.2 (fisher-r6y D190, D196 and D198) by an",
        "author who writes no search code and no check. Written by derive.py on",
        "python-chess 1.11.2. Nothing here came from fisher.", *lines))


def case_file(name, fen, earlier, depth, found):
    return header(
        f"Case {name}: {fen}, earlier moves {earlier}, depth {depth}.",
        "Every variation from the root that plain minimax plays when it looks past the",
        "horizon without cutoffs (D119 and D121) and leaves out a capture that loses",
        "there (D198), one per line: its moves in UCI form separated by one space, a tab,",
        "and what is played below it (README.md). The lines are sorted as bytes; the",
        "order says nothing about a search.",
    ) + "".join(f"{' '.join(variation)}\t{below}\n" for variation, below, _ in found)


def case_row(name, fen, earlier, depth, found):
    plies = Counter(len(variation) for variation, _, _ in found)
    below = Counter(value for _, value, _ in found)
    return [name, fen, earlier, str(depth), str(len(found)), str(max(plies)),
            " ".join(str(plies[ply]) for ply in range(1, max(plies) + 1)),
            str(len({" ".join(reached.split()[:4]) for _, _, reached in found})),
            " ".join(f"{value}={below[value]}" for value in BELOW if below[value])]


# Nine groups chosen by hand, one for each losing capture the corpus meets
# past the horizon: (name, case, the position, the losing capture, its value,
# a quiet move from that position, the variation kept beside it, the value of
# its last move, why it is kept). README.md counts each value.
TAKEN_IN_CHECK = "a1a2 h8g7 a2b3 b2b1q c1b2 b1b2"
GROUPS = [
    ("queen-takes-a-defended-rook", "promotion-depth-2", "b7b8q c8g8", "b8g8", -400, "b8b7",
     "b7b8r c8g8 b8g8", 0, EQUAL),
    ("queen-takes-the-bishop-on-b2-king-on-g8", "last-pawn-depth-3",
     "a1a2 h8g8 a2b3 b2b1q c1b2", "b1b2", -600, "b1a1", TAKEN_IN_CHECK, -600, IN_CHECK),
    ("queen-takes-the-bishop-on-b2-king-on-h7", "last-pawn-depth-3",
     "a1a2 h8h7 a2b3 b2b1q c1b2", "b1b2", -600, "b1a1", TAKEN_IN_CHECK, -600, IN_CHECK),
] + [
    (f"queen-takes-the-bishop-on-c1-kings-on-{king}-and-{black}", "last-pawn-depth-3",
     f"a1b1 h8{black} b1c2 b2b1q c2{king}", "b1c1", -600, "b1a1",
     f"a1b1 h8{black} b1c2 b2b1q c2c3 b1c1", 300, WINNING)
    for king in ("d1", "d2") for black in ("g7", "g8", "h7")
]


def captures_file(cases):
    """The groups, each claim about a move found again from its position."""
    text = header(
        "Nine groups of three variations, one for each losing capture the corpus meets at",
        "the horizon or past it with the side to move not in check. One variation per",
        "line: the group, the case, `left-out` or `played`, the variation, the static",
        "exchange value of its last move in centipawns (- when that move takes nothing),",
        "why it is left out or played, and what is played below it (- when left out).",
        "The first two of a group leave one position: a capture that loses, and a quiet",
        "move. The third is played. README.md says what each group tells apart.",
    )
    for name, case, position, losing, value, quiet, kept, kept_value, why in GROUPS:
        fen, earlier, depth, found = cases[case]
        inside = {" ".join(variation): below for variation, below, _ in found}

        def last_move(variation):
            board, _ = at_the_root(fen, earlier)
            *before, last = variation.split()
            for move in before:
                board.push_uci(move)
            move = chess.Move.from_uci(last)
            assert move in board.legal_moves, variation
            worth = exchange.value(board, move) if board.is_capture(move) else None
            return selective(board, len(before), depth), worth, move.promotion

        assert inside[position] == EVERY_LOSES, name
        assert last_move(f"{position} {losing}") == (True, value, None) and value < 0, name
        assert last_move(f"{position} {quiet}") == (True, None, None), name
        assert not {f"{position} {losing}", f"{position} {quiet}"} & set(inside), name
        out_of_check, worth, _ = last_move(kept)
        assert worth == kept_value, name
        assert why == (WINNING if worth > 0 else EQUAL if worth == 0 else IN_CHECK), name
        assert out_of_check == (why != IN_CHECK), name
        for verdict, variation, shown, reason, below in (
                ("left-out", f"{position} {losing}", str(value), LOSING, "-"),
                ("left-out", f"{position} {quiet}", "-", QUIET, "-"),
                ("played", kept, str(kept_value), why, inside[kept])):
            text += "\t".join([name, case, verdict, variation, shown, reason, below]) + "\n"
    # One group for each position that has captures and plays none.
    positions = sorted((case, " ".join(variation)) for case, (_, _, _, found) in cases.items()
                       for variation, below, _ in found if below == EVERY_LOSES)
    assert positions == sorted((case, position) for _, case, position, *_ in GROUPS)
    return text


def changes_file(cases, retained):
    """Every variation whose row differs from the retained one."""
    text = header(
        "Every variation whose row in variations/ differs from the retained row in the",
        "directory above. One per line: the case, the variation, what was played below",
        "it, and what is now (`left-out` when the variation is gone). No variation is new.",
    )
    for case, (fen, earlier, depth, found) in cases.items():
        now = {" ".join(variation): below for variation, below, _ in found}
        before = retained[case]
        assert set(now) <= set(before), case
        losing = {variation for variation, below in now.items() if below == EVERY_LOSES}
        for variation in sorted(before):
            after = now.get(variation, "left-out")
            if after == before[variation]:
                continue
            if after == "left-out":
                # It goes through a position where every capture loses.
                assert any(variation.startswith(position + " ") for position in losing), variation
            else:
                assert (before[variation], after) == (MOVES, EVERY_LOSES), variation
            text += f"{case}\t{variation}\t{before[variation]}\t{after}\n"
    return text


def files():
    """Every derived file: its path below this directory and its text."""
    sums = dict(line.split("  ")[::-1] for line in
                (PARENT / "SHA256SUMS").read_text().splitlines())
    assert digest((PARENT / "SHA256SUMS").read_bytes()) == INPUTS[PARENT / "SHA256SUMS"]
    for path, stated in sums.items():
        assert digest((PARENT / path).read_bytes()) == stated, path

    # Only the name, FEN, earlier moves and depth of each case are read here.
    cases = {name: (fen, earlier, int(depth), variations(fen, earlier, int(depth)))
             for name, fen, earlier, depth, *_ in rows(PARENT / "cases.tsv")}
    retained = {case: dict(rows(PARENT / f"variations/{case}.tsv")) for case in cases}
    changed = {case for case, (_, _, _, found) in cases.items()
               if {" ".join(variation): below for variation, below, _ in found} != retained[case]}

    written = {"cases.tsv": header(
        "One case per line, in the fields of ../cases.tsv: name, FEN, the earlier moves",
        "from the FEN to the root (- for none), depth, the number of variations, the",
        "deepest ply, the number of variations at each ply from ply 1, the number of",
        "different positions the variations reach (pieces, side to move, castling rights",
        "and legal en passant; no clock), and the number of variations for each thing",
        "played below them. files.tsv says where the variations of each case are.",
    ) + "".join("\t".join(case_row(name, *case)) + "\n" for name, case in cases.items())}
    for old, new in zip(rows(PARENT / "cases.tsv"), rows_of(written["cases.tsv"])):
        assert (old == new) == (old[0] not in changed) and old[:4] == new[:4], new
    for case in changed:
        written[f"variations/{case}.tsv"] = case_file(case, *cases[case])
    written["losing-captures.tsv"] = captures_file(cases)
    written["changes.tsv"] = changes_file(cases, retained)

    # The other files above, written again by the script above from the
    # variations derived here. Each row is judged again on the way.
    above = module("above", PARENT / "derive.py")
    derived = [(name, fen, earlier, depth, found)
               for name, (fen, earlier, depth, found) in cases.items()]
    above.check_played(derived)
    above.check_whole_searches(derived)
    again = {
        "same-position.tsv": above.same_position_file(cases[above.SAME_POSITION_CASE][3]),
        "outside.tsv": above.outside_file(derived),
        "retries.tsv": above.retries_file(derived),
        "repeats.tsv": above.repeats_file(derived),
        "traces.tsv": above.traces_file(derived),
    }
    for case in sorted(set(cases) - changed):
        again[f"variations/{case}.tsv"] = above.case_file(case, *cases[case])
    for path, text in again.items():
        assert text.encode() == (PARENT / path).read_bytes(), path

    data = {path for path in sums if path.endswith(".tsv")}
    here = {path for path in written if path in data}
    assert here | set(again) == data and not here & set(again)
    manifest = header(
        "Where each data file of the successor corpus is. One per line: its path in the",
        "corpus, `retained` for the file of that path in the directory above, unchanged,",
        "or `successor` for the file of that path here, and its SHA-256.",
    )
    for path in sorted(data | {"losing-captures.tsv"}):
        where = "retained" if path in again else "successor"
        text = again.get(path, written.get(path))
        manifest += f"{path}\t{where}\t{digest(text.encode())}\n"
    written["files.tsv"] = manifest
    texts = {path: text.encode() for path, text in written.items()}
    for script in ("derive.py", "cross-check.py", "reference-count.py"):
        texts[script] = (HERE / script).read_bytes()
    written["SHA256SUMS"] = "".join(f"{digest(texts[path])}  {path}\n" for path in sorted(texts))
    for case, (_, _, _, found) in cases.items():
        print(f"{'successor' if case in changed else 'retained'}\t{case}\t"
              f"{len(retained[case])} variations before, {len(found)} now")
    return written


def rows_of(text):
    return [line.split("\t") for line in text.splitlines() if not line.startswith("#")]


def assemble(target):
    """The whole corpus in a new directory, each file as files.tsv states it."""
    target.mkdir()
    (target / "variations").mkdir()
    listed = rows(HERE / "files.tsv")
    for path, where, stated in listed:
        data = ((PARENT if where == "retained" else HERE) / path).read_bytes()
        assert digest(data) == stated, path
        (target / path).write_bytes(data)
    print(f"assembled {len(listed)} files")


def main():
    assert chess.__version__ == "1.11.2", chess.__version__
    if len(sys.argv) == 3 and sys.argv[1] == "--assemble":
        return assemble(Path(sys.argv[2]))
    if sys.argv[1:] not in (["--check"], ["--write"]):
        raise SystemExit("usage: derive.py --check | --write | --assemble <new directory>")
    written = files()
    if sys.argv[1] == "--write":
        for path, text in written.items():
            (HERE / path).write_bytes(text.encode())
        print(f"wrote {len(written)} files")
        return
    wrong = [path for path, text in written.items()
             if not (HERE / path).is_file() or (HERE / path).read_bytes() != text.encode()]
    expected = set(written) | {"README.md", "derive.py", "cross-check.py", "reference-count.py"}
    extra = sorted(path for path in (str(p.relative_to(HERE)) for p in HERE.rglob("*") if p.is_file())
                   if path not in expected)
    if wrong or extra:
        raise SystemExit(f"differs from the derivation: {wrong + extra}")
    print(f"{len(written)} files are as derived")


if __name__ == "__main__":
    main()
