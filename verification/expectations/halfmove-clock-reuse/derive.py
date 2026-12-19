"""Derives cases.tsv: the staged inputs and their expected root scores.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv, on python-chess 1.11.2. Nothing here came from fisher.

    python3 -I derive.py > cases.tsv
    python3 -I derive.py controls     # the derivation depends on the pinned tables, refuses others

Each root is scored at depths 1 and 2 by reference.py (or tables.py for a root
with tables) and by minimax.py, and the script stops if the two differ
anywhere. Expected values depend on the root alone: the seed only decides what
an earlier `go` left in the transposition table, which exact mode must not let
change the result. The best move at depth 2 follows D73: the best score, and
among equal best the depth-1 best if it is still equal best, otherwise legal
order. Mirrored cases swap the colors with python-chess's Board.mirror.
A root with tables is scored from a directory that holds only the tables
pinned.py lists, each checked against sources.sha256.
"""

import sys
from pathlib import Path

import chess

sys.path.insert(0, str(Path(__file__).resolve().parent))
import minimax  # noqa: E402
import pinned  # noqa: E402
import reference  # noqa: E402
import tables  # noqa: E402

HERE = Path(__file__).resolve().parent
SYZYGY = None  # set by written() to the directory of the pinned tables

W1_SEED = "q6k/8/4Q1K1/p2r4/8/8/8/2B5 w - - {} 1"
W1_ROOT = "q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - {} 1"
W2_SEED = "3K4/1k6/8/8/2B4r/8/8/8 w - - {} 1"
W2_ROOT = "3K4/1k6/8/8/2B2r2/8/8/8 b - - 0 1"
W3_SEED = "1K6/8/1k6/1r6/8/2B5/8/8 w - - {} 1"
W3_ROOT = "1K6/8/1k6/3r4/8/2B5/8/8 b - - 0 1"
W4_SEED = "8/5R2/8/8/6r1/3K4/k7/8 b - - 0 1"
W4_ROOT = "8/5R2/8/8/6r1/B2K4/k7/8 b - - 0 1"

# name, seed fen, seed go, root fen, root moves listed, tables, discovery
CASES = [
    ("w1-97", W1_SEED.format(0), "go depth 1", W1_ROOT.format(97), "a5a4 d8d5", False, "coordinator"),
    ("w1-98-hundredth-ply", W1_SEED.format(0), "go depth 1", W1_ROOT.format(98), "a5a4 d8d5 d8e8", False, "stager"),
    ("w1-99", W1_SEED.format(0), "go depth 1", W1_ROOT.format(99), "a5a4 d8d5", False, "stager"),
    ("w1-96-control", W1_SEED.format(0), "go depth 1", W1_ROOT.format(96), "a5a4 d8d5", False, "stager"),
    ("w1-95-control", W1_SEED.format(0), "go depth 1", W1_ROOT.format(95), "a5a4 d8d5", False, "stager"),
    ("w1-reverse-96", W1_SEED.format(98), "go depth 1", W1_ROOT.format(96), "a5a4 d8d5", False, "stager"),
    ("w1-reverse-95", W1_SEED.format(97), "go depth 1", W1_ROOT.format(95), "a5a4 d8d5", False, "stager"),
    ("w2-98", W2_SEED.format(98), "go depth 1", W2_ROOT, "f4f3 f4h4", False, "coordinator"),
    ("w2-99", W2_SEED.format(99), "go depth 1", W2_ROOT, "f4f3 f4h4", False, "stager"),
    ("w2-97", W2_SEED.format(97), "go depth 1", W2_ROOT, "f4f3 f4h4", False, "stager"),
    ("w3-97", W3_SEED.format(97), "go depth 1", W3_ROOT, "b6b5 d5b5", False, "coordinator"),
    ("w3-98", W3_SEED.format(98), "go depth 1", W3_ROOT, "b6b5 d5b5", False, "stager"),
    ("w3-96", W3_SEED.format(96), "go depth 1", W3_ROOT, "b6b5 d5b5", False, "stager"),
    ("w4-tables", W4_SEED, "go depth 2 searchmoves a2a3", W4_ROOT, "g4g3 a2a3", True, "coordinator"),
]


def mirror_fen(fen):
    return chess.Board(fen).mirror().fen()


def mirror_moves(text):
    out = []
    for word in text.split():
        if word.startswith("go") or word in ("depth", "searchmoves") or word.isdigit():
            out.append(word)
            continue
        m = chess.Move.from_uci(word)
        out.append(chess.Move(chess.square_mirror(m.from_square), chess.square_mirror(m.to_square), m.promotion).uci())
    return " ".join(out)


def scored(fen, depth, listed, with_tables):
    if with_tables:
        _, rows = tables.scores(fen, depth, SYZYGY, listed)
        first = [(s, m) for s, m, _ in rows]
        second = minimax.root(fen, depth, SYZYGY, listed)
    else:
        first = [(s, m) for s, m, _ in reference.scores(fen, depth, listed)]
        second = minimax.root(fen, depth, None, listed)
    if sorted(first, key=lambda r: r[1]) != sorted(second, key=lambda r: r[1]):
        raise SystemExit(f"references differ at {fen} depth {depth}: {first} {second}")
    return first  # best first, equal scores in legal order


def d73(depth1, depth2):
    """Reported order at depth 2: by score; among equal best, the depth-1 best
    first if still equal best, then legal order (rows already in legal order
    among equal scores)."""
    top = depth2[0][0]
    previous = depth1[0][1]
    equal = [r for r in depth2 if r[0] == top]
    if len(equal) > 1 and any(m == previous for _, m in equal):
        equal = [r for r in equal if r[1] == previous] + [r for r in equal if r[1] != previous]
    return equal + [r for r in depth2 if r[0] != top]


def written(names=pinned.TABLES):
    """cases.tsv as derive.py writes it from the tables `names` alone."""
    import contextlib
    import io
    global SYZYGY
    with pinned.listed(names) as directory, contextlib.redirect_stdout(io.StringIO()) as text:
        SYZYGY = directory
        write()
    return text.getvalue()


def controls():
    """Shows that the derivation depends on the pinned tables and refuses
    anything else. Each line ends the run if it does not hold."""
    staged = (HERE / "cases.tsv").read_text()
    if written() != staged:
        raise SystemExit("the pinned tables do not give cases.tsv")
    print("with the three listed tables: cases.tsv, byte for byte")
    for name in pinned.TABLES:
        same = written(tuple(t for t in pinned.TABLES if t != name)) == staged
        print(f"without {name}: cases.tsv {'unchanged' if same else 'CHANGES'}")
        if same == (name == "KRvKR.rtbw"):
            raise SystemExit(f"without {name} the result was expected to {'change' if same else 'stay'}")
    print("    (without KRvKR.rtbw the largest table has three pieces, so D128 probes nothing below the "
          "root of witness 4 and both walks score a2a3 by evaluation)")
    for label, names in (("an unlisted table", ("KRvKR.rtbw", "KQvK.rtbw")),):
        try:
            with pinned.listed(names):
                pass
            raise SystemExit(f"pinned.py accepted {label}")
        except SystemExit as e:
            if "accepted" in str(e):
                raise
            print(f"pinned.py refuses {label}: {e}")
    real = pinned.digests
    pinned.digests = lambda: {k: "0" * 64 for k in real()}
    try:
        with pinned.listed():
            pass
        raise SystemExit("pinned.py accepted a table whose digest differs")
    except SystemExit as e:
        if "accepted" in str(e):
            raise
        print(f"pinned.py refuses a table whose digest differs: {e}")
    finally:
        pinned.digests = real
    after = chess.Board("8/5R2/8/8/6r1/3K4/k7/8 b - - 0 1")
    after.push_uci("g4g7")
    after.halfmove_clock = 0
    with pinned.listed(("KRvKR.rtbw", "KRvKR.rtbz")) as directory:
        try:
            minimax.Probe(directory).wdl(after)
            raise SystemExit("minimax.py answered a probe whose capture table is missing")
        except SystemExit as e:
            if "answered" in str(e):
                raise
            print(f"minimax.py stops when a table is missing: {e}")
    print("controls hold")


def main():
    if sys.argv[1:] == ["controls"]:
        controls()
    elif sys.argv[1:]:
        raise SystemExit(__doc__)
    else:
        sys.stdout.write(written())


def write():
    print("# Expected root values for fisher-3awv. Derived on 2026-12-19 by derive.py (python-chess 1.11.2),")
    print("# from reference.py or tables.py and minimax.py, which agree on every root move at depths 1 and 2.")
    print("# Nothing here came from fisher. The seed search runs first in the retained and cleared forms, not in the fresh ones; see README.md.")
    print("name\tseed_fen\tseed_go\troot_fen\troot_go\tsyzygy\tdepth1\tdepth2_reported_order\tbestmove\tdiscovered_by")
    rows = []
    for case in CASES:
        rows.append(case)
        name, seed, seed_go, root, listed, tb, who = case
        rows.append((name + "-mirrored", mirror_fen(seed), mirror_moves(seed_go), mirror_fen(root),
                     mirror_moves(listed), tb, "stager"))
    for name, seed, seed_go, root, listed, tb, who in rows:
        moves = listed.split()
        d1 = scored(root, 1, moves, tb)
        d2 = d73(d1, scored(root, 2, moves, tb))
        fmt = lambda rows: ", ".join(f"{m} {s}" for s, m in rows)
        print("\t".join([name, seed, seed_go, root, f"go depth 2 searchmoves {listed}",
                         "verification/fixtures/syzygy" if tb else "-", fmt(d1), fmt(d2), d2[0][1], who]))


if __name__ == "__main__":
    main()
