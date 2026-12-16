"""The chosen roots of a kings-only fortress, from the reference.

Written on 2026-12-05 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4, on python-chess 1.11.2 and Python 3.9.6. Run from this
directory:

    python3 -I fortress.py --evaluation=tables 'k2b1b2/p1pPp1p1/P1P1P1P1/8/8/8/8/7K w - - 0 1'
    python3 -I fortress.py --evaluation=material 'k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1'

For the eleven chosen roots of crates/search/src/tests/draws/
second_occurrence.rs (the fortress with White to move at depths 4 to 6, with
Black to move at depths 4 to 6, and after h1g1 a8b8 g1h1 b8a8 h1g1 a8b8 at
depths 1 to 5), it prints every root move's score and the lengths of all its
best variations. The search is ../searchmoves/reference.py past the horizon,
without cutoffs and with no cap on the variations it lists. A draw is D119,
or D121 as ../past-the-horizon/second-occurrence.py decides it.

Then, for each broken draw rule that those tests run, it prints the errors
the first failing root move can give, one row per chosen root, as
`check_root_move` words them. The order of the root moves is fisher's and is
left free, so a row lists every root move's error; "" means the row may
pass. The broken rules are D119 alone, any second occurrence (one before the
root counted), an occurrence at the root counted, and D121 only at the
horizon. A variation that goes on past a draw is caught by the prefixes,
which this script does not model.

With --evaluation=material on the second FEN, the fortress of
second_occurrence.rs, it prints CHOSEN, WITHOUT_THE_SECOND_OCCURRENCE and
COUNTING_BEFORE_THE_ROOT as they were worked out by hand there. With
--evaluation=tables on the first, it prints the successors that file stages.
"""

import importlib.util
import sys
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "searchmoves"))
import reference  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "second_occurrence", HERE.parent / "past-the-horizon" / "second-occurrence.py")
second_occurrence = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(second_occurrence)

TWICE_ROUND = "h1g1 a8b8 g1h1 b8a8 h1g1 a8b8"
D119 = reference.drawn_by_rule


def roots(white_to_move):
    black_to_move = white_to_move.replace(" w ", " b ")
    return ([("the fortress, White to move", white_to_move, "-", d) for d in (4, 5, 6)]
            + [("the fortress, Black to move", black_to_move, "-", d) for d in (4, 5, 6)]
            + [("the fortress after two returns", white_to_move, TWICE_ROUND, d)
               for d in (1, 2, 3, 4, 5)])


def repeated_since(board, plies):
    return board.copy(stack=plies).is_repetition(2)


RULES = {
    "D121": lambda board, root, depth: second_occurrence.second_occurrence(board, root),
    "D119 alone": lambda board, root, depth: False,
    "any second occurrence": lambda board, root, depth: board.is_repetition(2),
    "an occurrence at the root counted": lambda board, root, depth: (
        len(board.move_stack) > root and repeated_since(board, len(board.move_stack) - root)),
    "D121 only at the horizon": lambda board, root, depth: (
        len(board.move_stack) - root == depth
        and second_occurrence.second_occurrence(board, root)),
}


def search(name, fen, earlier, depth, rule):
    """Each root move's UCI score and the sorted lengths of its best variations."""
    board = chess.Board(fen)
    for move in earlier.split() if earlier != "-" else []:
        board.push_uci(move)
    root = len(board.move_stack)
    reference.drawn_by_rule = lambda position: D119(position) or rule(position, root, depth)
    try:
        results, _ = reference.root(board, depth, None)
    finally:
        reference.drawn_by_rule = D119
    return {move.uci(): (reference.uci_score(score), sorted({len(pv) for pv in pvs}))
            for score, move, pvs in results}


def errors(name, depth, got, wanted):
    """The errors a row can give, and whether it can pass."""
    case = f"{name} at depth {depth}"
    found, can_pass = set(), True
    for move, (score, lengths) in sorted(got.items()):
        want_score, want_lengths = wanted[move]
        if score != want_score:
            found.add(f"{case}: {move} scores {score}, not {want_score}")
            can_pass = False
            continue
        wrong = [length for length in lengths if length not in want_lengths]
        allowed = " or ".join(map(str, want_lengths))
        for length in wrong:
            unit = "ply" if length == 1 else "plies"
            found.add(f"{case}: {move} has a variation of {length} {unit}, not {allowed}")
        if wrong and len(wrong) == len(lengths):
            can_pass = False
    return sorted(found) + ([""] if can_pass else [])


def main():
    arguments = reference.evaluation_switch(sys.argv[1:])
    if len(arguments) != 1:
        raise SystemExit("usage: fortress.py --evaluation=material|tables '<FEN, White to move>'")
    reference.PAST_THE_HORIZON = True
    reference.PV_CAP = 10 ** 9
    chosen = roots(arguments[0])
    expected = [search(*row, RULES["D121"]) for row in chosen]
    print("# chosen roots: root move, score, variation lengths")
    for (name, fen, earlier, depth), moves in zip(chosen, expected):
        print(f"{name} at depth {depth}:",
              "; ".join(f"{move} {score} {','.join(map(str, lengths))}"
                        for move, (score, lengths) in sorted(moves.items())))
    for rule_name, rule in RULES.items():
        if rule_name == "D121":
            continue
        print(f"# {rule_name}: the errors each row can give")
        for (name, fen, earlier, depth), wanted in zip(chosen, expected):
            got = search(name, fen, earlier, depth, rule)
            print(errors(name, depth, got, wanted))


if __name__ == "__main__":
    main()
