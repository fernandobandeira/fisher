"""Checks behind the restaging of fisher-ycgn (2026-12-08), past the horizon
and under PeSTO's tables. Written by an author who implements none of
fisher-7vo, without reading fisher's search. Usage, from the repository root,
with python-chess 1.11.2:

    python3 -I verification/expectations/searchmoves/restaged.py

For every search of the restaged sessions (CASES: position, depth, listed
moves) it prints, at each depth from 1 to the search's:

- each eligible root move's score and principal variations from reference.py
  --past-the-horizon --evaluation=tables (D119), the source of the values;
- whether the same score and the same variations (at most four) come from
  ../piece-square-tables/restage.py's root_moves, a search with cutoffs that
  also scores the second occurrence after the root (D121), as fisher's search
  on main does; "agree" or the difference;
- where reference.py's search without cutoffs is too slow (D152: from the
  starting position past depth 2, where captures past the horizon multiply),
  the scores and variations of restage.py's root_moves alone, marked so, as
  fisher-b2e.3 restaged the starting position (its README, "The confidence
  check");
- whether the horizon is quiet under D145 at every depth up to this one: no
  position at the horizon has a capture, a promotion to a queen, a check or
  no legal move, in the tree of every eligible root move. Where it is, the
  total since the go is the count of reference.py's search, which plays
  nothing past such a horizon; "{nodes}" otherwise. Only the depth-1 total,
  and the depth-2 total below one eligible root move, are written literal in
  the sessions (README.md, fisher's node rule).

The exit status is 1 if any score or variation differs.
"""

from pathlib import Path
import sys

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "piece-square-tables"))
sys.argv = sys.argv[:1]  # restage.py reads its arguments only as a script
import reference as R  # noqa: E402
import restage  # noqa: E402

START = chess.STARTING_FEN
PROMOTION = "3N4/KP6/8/1p6/8/8/8/4k3 w - - 0 1"
CASES = [
    (START, 1, "e2e4 e2e4 d2d4"),
    (START, 1, "e2e5 a1a8"),
    (START, 1, "e2e5 g1f3"),
    (START, 2, "c2c3"),
    (START, 1, "b2b3 h2h4"),
    (START, 1, "h2h4 b2b3"),
    (START, 4, "d2d4"),
    (START, 5, "e2e4"),
    (PROMOTION, 3, ""),
    (PROMOTION, 1, "b7b8 b7b8r b7b8r b7b8b"),
    (PROMOTION, 2, "a7b8"),
    (PROMOTION, 4, "b7b8r b7b8b a7b8"),
    (PROMOTION, 3, "a7b8 b7b8b"),
    (PROMOTION, 1, "b7b8b b7b8b a7b8"),
    (PROMOTION, 3, "a7b8 b7b8b b7b8r"),
]


def eligible_moves(board, listed):
    legal = list(board.legal_moves)
    named = []
    for text in listed.split():
        move = chess.Move.from_uci(text)
        if move in legal and move not in named:
            named.append(move)
    return [m for m in legal if m in named] or legal


def quiet(board, moves, depth):
    rules = restage.Rules(len(board.move_stack))
    for move in moves:
        board.push(move)
        ok = all(restage.horizon_quiet(board, rules, d) for d in range(0, depth))
        board.pop()
        if not ok:
            return False
    return True


def main():
    R.PAST_THE_HORIZON = True
    R.EVALUATION = "tables"
    restage.use_evaluation("tables")
    failed = False
    for fen, depth, listed in CASES:
        board = chess.Board(fen)
        moves = eligible_moves(board, listed)
        names = set(moves)
        print(f"$ reference.py --past-the-horizon --evaluation=tables '{fen}' {depth} {listed}".rstrip())
        total = 0
        for d in range(1, depth + 1):
            cut = {r.move: r for r in restage.root_moves(board, d) if r.move in names}
            is_quiet = quiet(board, moves, d)
            if fen == START and d > 2:
                print(f"depth {d}: {{nodes}} ({'quiet' if is_quiet else 'not quiet'} under D145);"
                      " restage.py's root_moves alone (D152)")
                for root in restage.best_first(cut.values()):
                    shown = [" ".join(m.uci() for m in v) for v in root.variations]
                    more = " (and more)" if len(shown) >= R.PV_CAP else ""
                    print(f"    {root.move.uci()} {R.uci_score(root.score)} {shown}{more}")
                continue
            results, nodes = R.root(board, d, set(names) if listed else set())
            total += nodes
            print(f"depth {d}: total since go {total if is_quiet else '{nodes}'}"
                  f" ({'quiet' if is_quiet else 'not quiet'} under D145)")
            for score, move, pvs in sorted(results, key=lambda r: -r[0]):
                shown = [" ".join(m.uci() for m in pv) for pv in pvs[:R.PV_CAP]]
                other = cut[move]
                theirs = [" ".join(m.uci() for m in v) for v in other.variations]
                verdict = "agree" if (other.score == score and theirs == shown) else (
                    f"DIFFER: restage.py {R.uci_score(other.score)} {theirs}")
                if verdict != "agree":
                    failed = True
                more = " (and more)" if len(pvs) >= R.PV_CAP else ""
                print(f"    {move.uci()} {R.uci_score(score)} {shown}{more}; D121 with cutoffs {verdict}")
        print()
        sys.stdout.flush()
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
