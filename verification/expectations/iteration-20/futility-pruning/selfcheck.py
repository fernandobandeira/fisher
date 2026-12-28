"""Checks of the tables and tools here, so that agreement means something.

    python3 selfcheck.py STOCKFISH

- Stockfish, which shares no code with python-chess or plain.py, lists the same
  legal moves and finds the same checks at every position of cases.tsv,
  corpus.tsv and replies.tsv.
- successors.tsv lays over the retained tables, and refuses a table with one
  cell changed.
- An altered evaluation, check, omission, count or answer is refused, one at a
  time, in both colors.
- Each killer move of forms.tsv is the last reply of replies.tsv, in each color
  and for each slot. Every other reply is refused in its place.
"""

import sys

import chess

import futility
from futility import HERE
import cases
import plain
import successors  # noqa: F401  Before witness, which puts folders with another derive.py first.
import witness  # Before replies, which puts iteration 18's folder first, and its witness.py.
import replies
from tables import rows


def expect(what, holds):
    if not holds:
        sys.exit(f"FAILS: {what}")
    print(f"holds: {what}")


def refuses(what, act):
    try:
        act()
    except (ValueError, SystemExit):
        print(f"refuses: {what}")
        return
    sys.exit(f"FAILS: accepts {what}")


def corpus_row(row):
    """Reads one row of corpus.tsv against plain.py alone."""
    told = [entry.split() for entry in row["moves"].split(", ")]
    for move, worth, *check in told:
        if plain.predicted(row["fen"], move) != (int(worth), bool(check)):
            raise ValueError(f"{row['id']}: {move}")


def engine_agrees(engine):
    """Legal moves and checks at every position, by Stockfish."""
    asked = {row["fen"]: None for name in ("cases", "corpus") for row in rows(HERE / f"{name}.tsv")}
    asked |= {row["position"]: None for row in rows(HERE / "replies.tsv")}
    moves = 0
    for fen in asked:
        board = chess.Board(fen)
        legal, check = engine.position(fen)
        if sorted(legal) != sorted(move.uci() for move in board.legal_moves) or check != board.is_check():
            raise ValueError(f"Stockfish has other legal moves at {fen}")
        for move in legal:
            moves += 1
            if engine.position(fen, (move,))[1] != plain.predicted(fen, move)[1]:
                raise ValueError(f"Stockfish says otherwise of the check by {move} in {fen}")
    return len(asked), moves


def overlay():
    for name in dict.fromkeys(cell["file"] for cell in rows(HERE / "successors.tsv")):
        found = futility.laid_over(name, rows)
        expect(f"successors.tsv lays over {len(found)} rows of {name}", found)
        first = next(cell for cell in rows(HERE / "successors.tsv") if cell["file"] == name)

        def altered(path):
            read = rows(path)
            if path.name == name.split("/")[1]:
                for row in read:
                    row[first["field"]] += "0"
            return read

        refuses(f"{name} with {first['field']} changed", lambda: futility.laid_over(name, altered))


def altered_rows():
    for row in rows(HERE / "corpus.tsv")[:2]:
        first, *rest = row["moves"].split(", ")
        move, worth, *check = first.split()
        corpus_row(row)
        refuses(f"{row['id']} with the evaluation of {move} one more",
                lambda: corpus_row(dict(row, moves=", ".join([" ".join([move, str(int(worth) + 1), *check]), *rest]))))
        refuses(f"{row['id']} with the check of {move} the other way",
                lambda: corpus_row(dict(row, moves=", ".join([f"{move} {worth}{'' if check else ' check'}", *rest]))))


def wrong_outcomes():
    """An outcome written by hand that is wrong must stop cases.py."""
    futility.installed()
    found = {one.id: one for one in cases.everything()}
    changes = (("evaluation-equal-to-alpha", dict(keeps={"c3d5": "evaluation", "a1d1": "evaluation"})),
               ("evaluation-equal-to-alpha-mirrored", dict(keeps={"c6d4": "evaluation", "a8d8": "evaluation"})),
               ("control", dict(answer="at least")), ("control-mirrored", dict(answer="at least")),
               ("castling-without-check", dict(keeps={"e1g1": "gives-check"})),
               ("pawn-moves-count-nothing", dict(length=1)), ("best-is-unplayed", dict(variation=("a1d1",))))
    for name, change in changes:
        wrong = cases.replace(found[name], **change)
        expect(f"{name} with {next(iter(change))} changed is refused", cases.differences(wrong, cases.ask(wrong)))
        expect(f"{name} as written holds", not cases.differences(found[name], cases.ask(found[name])))


def killer_moves(told, forms):
    """Reads the killer rows of forms.tsv against replies.tsv alone. The right
    order is that of replies.tsv, and the wrong one has its last reply first."""
    orders, slots = {}, []
    for row in told:
        orders.setdefault(row["id"], []).append(row["reply"])
    for row in forms:
        if row["form"].startswith("killer"):
            order = orders[row["id"]]
            if [row[side].split(",")[0].split() for side in ("right", "wrong")] != [order, [order[-1], *order[:-1]]] or \
                    row["shown"] != "yes":
                raise ValueError(f"{row['id']}, {row['form']}: {row['wrong']}")
            slots.append((row["id"], row["form"]))
    wanted = [(name, f"killer-of-the-{slot}") for name in replies.LAST for slot in ("ply", "next-ply")]
    if sorted(slots) != sorted(wanted):
        raise ValueError(f"killer rows: {slots}")
    return {name: order[-1] for name, order in orders.items()}


def killers():
    told, forms = rows(HERE / "replies.tsv"), rows(HERE / "forms.tsv")
    expect(f"the killer moves are the last replies, {' '.join(replies.LAST.values())}", killer_moves(told, forms) == replies.LAST)
    for name, board, beta in replies.families():
        order, last = replies.last_reply(name, board, beta, replies.LAST[name])
        for other in order[:-1]:
            wrong = " ".join([other, *(move for move in order if move != other)])
            for form in ("killer-of-the-ply", "killer-of-the-next-ply"):
                refuses(f"{name}, {form} with {other} for {last}, in the table", lambda: killer_moves(told, [
                    dict(row, wrong=wrong + ",") if (row["id"], row["form"]) == (name, form) else row for row in forms]))
            refuses(f"{name} with {other} for {last}, in replies.py", lambda: replies.last_reply(name, board, beta, other))
    refuses("forms.tsv without its last killer row", lambda: killer_moves(told, [
        row for row in forms if (row["id"], row["form"]) != (name, "killer-of-the-next-ply")]))


if __name__ == "__main__":
    for row in rows(HERE / "corpus.tsv"):
        corpus_row(row)
    expect("every row of corpus.tsv by plain.py", True)
    overlay()
    altered_rows()
    wrong_outcomes()
    killers()
    positions, moves = engine_agrees(witness.Engine(sys.argv[1]))
    expect(f"Stockfish agrees on {moves} moves of {positions} positions", moves)
