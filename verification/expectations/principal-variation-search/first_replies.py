"""Writes the first replies that change when losing captures come last.

Written on 2026-12-16 by an author who implements nothing in iteration 16
(fisher-qda.5) and wrote no check for it. No value came from fisher's search. The
order is fisher-r6y D196: winning captures, equal captures, quiet moves,
losing captures. ../static-exchange-evaluation/exchange.py gives each
capture its class, and derive.py gives the order within a class and every
score. Usage, from this directory, with python-chess 1.11.2:

    python3 -I -B first_replies.py            # writes first-replies.tsv
    python3 -I -B first_replies.py --check    # exits 1 if it differs

Either way it derives every line of nodes.tsv and plays.tsv again in the
new order, and stops if anything but a first reply differs from them.
"""

from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "static-exchange-evaluation"))
sys.path.insert(0, str(HERE))  # First, because both folders have a derive.py.

import chess  # noqa: E402

import derive  # noqa: E402
import exchange  # noqa: E402

PLACES = {"winning": 0, "equal": 1, "quiet": 2, "losing": 3}

HEADER = """\
# Staged for fisher-qda.5 on 2026-12-16 by an author who implements nothing in
# iteration 16. Written by first_replies.py with python-chess 1.11.2,
# ../static-exchange-evaluation/exchange.py and derive.py. Not active.
# README.md says what each field means.
# Fields: name, move, first reply in plays.tsv, first reply in the new order: a UCI move, or quiet for any one quiet move
"""


def place(board, move):
    """Where `move` sorts: its class, then the retained order within it."""
    retained = derive.capture_key(board, move)
    if retained is None:
        return (PLACES["quiet"], 0, 0)
    # exchange.py has no value for a promotion that takes no piece, and
    # refuses it here. No position below has one.
    worth = exchange.value(board, move)
    taken, taking = retained
    return (PLACES[exchange.class_of(worth)], -taken, -taking)


def new_order(board, table_move):
    """derive.fisher_order in the new order: the order a node with no killer
    move and no history tries its moves in."""
    legal = derive.LEGAL_ORDER[board.fen()].split()
    assert sorted(legal) == sorted(move.uci() for move in board.legal_moves), board.fen()
    index = {text: number for number, text in enumerate(legal)}
    order = sorted(legal, key=lambda text: (
        text != table_move, place(board, chess.Move.from_uci(text)), index[text]))
    return order, index


def new_first_reply(board):
    """derive.first_reply in the new order. A capture where one comes alone
    first; `quiet` where every capture loses, so a quiet move comes before
    them. None where nothing is taken, as in plays.tsv, and where two
    captures share the first place."""
    places = sorted((place(board, move), move.uci()) for move in board.legal_moves)
    captures = [entry for entry in places if entry[0][0] != PLACES["quiet"]]
    if not captures:
        return None
    if places[0][0][0] == PLACES["quiet"]:
        return "quiet"
    if len(places) > 1 and places[0][0] == places[1][0]:
        return None
    return places[0][1]


def retained_lines(name):
    return [tuple(line.split("\t")) for line in (HERE / name).read_text().splitlines()
            if line and not line.startswith("#")]


def main():
    derive.fisher_order = new_order
    derive.first_reply = new_first_reply
    traces = [(node, derive.trace(*node)) for node in derive.NODES]
    nodes = [line for _, lines in traces for line in lines]
    plays = [line for (name, fen, remaining, _, _), lines in traces
             for line in derive.plays(name, fen, remaining, lines)] + derive.seeded(nodes)

    if nodes != retained_lines("nodes.tsv"):
        raise SystemExit("the new order changes nodes.tsv")
    retained = retained_lines("plays.tsv")
    if len(plays) != len(retained):
        raise SystemExit(f"{len(plays)} lines derived, plays.tsv has {len(retained)}")
    changed = []
    for old, new in zip(retained, plays):
        if old == new:
            continue
        if old[0] != "play" or old[:-1] != new[:-1]:
            raise SystemExit(f"more than a first reply differs: {old} {new}")
        changed.append((old[1], old[2], old[-1], new[-1]))
    print(f"nodes.tsv: {len(nodes)} lines, none differs")
    print(f"plays.tsv: {len(plays)} lines, {len(changed)} first replies differ and nothing else")

    path = HERE / "first-replies.tsv"
    text = HEADER + "".join("\t".join(line) + "\n" for line in changed)
    if "--check" in sys.argv:
        if not path.exists() or path.read_text() != text:
            raise SystemExit(f"{path.name} differs from what first_replies.py writes")
        print(f"{path.name}: {len(changed)} lines, unchanged")
    else:
        path.write_text(text)
        print(f"{path.name}: {len(changed)} lines")


if __name__ == "__main__":
    main()
