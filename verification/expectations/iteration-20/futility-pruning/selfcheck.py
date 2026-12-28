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
- The six questions of the caller's length return what README.md says, and each
  tells a cutoff that forgets the length.
- Where the first move loses by mate, Stockfish finds no answer to that mate, and a
  search that plays on while the best score loses by mate charges one play more.
- coverage.py refuses the map without any one of its rows, with one row of a
  selection taken for another, without the mirrors, with another case, with a
  test under another name, and with tests 1 and 2 reading each other's rows.
"""

from collections import Counter
import sys

import chess

import futility
from futility import HERE
import cases
import coverage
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
               ("pawn-moves-count-nothing", dict(length=1)), ("best-is-unplayed", dict(variation=("a1d1",))),
               ("first-move-loses-by-mate", dict(score=-99997)), ("first-move-loses-by-mate-mirrored", dict(plays=3)))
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


# The trial's own return in each family, to the side that replies.
RETURNS = {"ten-replies": (-84, 1, "evaluation"), "eight-king-replies": (-365, 1, "evaluation"),
           "ten-quiet-replies": (0, 1, "draw")}


def caller_lengths():
    """The two old questions without a limit and the four new ones."""
    found = [(row["id"], chess.Board(row["fen"]), int(row["beta"])) for name in (replies.successors.EXPECTATIONS / "iteration-18", HERE)
             for row in rows(name / "nodes.tsv") if row["node-limit"] == "none"
             and row["id"].removesuffix("-mirrored") in RETURNS]
    expect("six questions ask for the caller's length, three in each color", len(found) == 6 and
           sorted(name.removesuffix("-mirrored") for name, *_ in found) == sorted([*RETURNS] * 2))
    for name, board, beta in found:
        value, _, trial, *_ = replies.asked(board, (), beta)
        forgets, *_ = replies.asked(board, (), beta, faults=("cutoff-without-length",))
        expect(f"{name}: the trial returns {trial.score}, {trial.origin}, and the caller beta and length 1",
               trial == RETURNS[name.removesuffix("-mirrored")] and value == (beta, 1, futility.model.UNRESOLVED))
        expect(f"{name}: a cutoff that forgets the length gives 0", forgets == value._replace(length=0))


def first_move_mated(engine):
    """The pair whose first move is mated, by Stockfish and by the wrong form."""
    found = [one for one in cases.everything() if one.mated]
    expect("one case has a first move that is mated, in both colors", len(found) == 2)
    for one in found:
        legal, check = engine.position(one.start, (one.first, one.mated))
        expect(f"{one.id}: Stockfish has a check and no move after {one.first} {one.mated}", check and not legal)
        right, wrong = cases.ask(one), cases.ask(one, ("played-while-losing-by-mate",))
        expect(f"{one.id}: the first move scores -99997", right.watch.moves[0]["asked"][0][3].score == 99997)
        told = [[(each["move"], each["omitted"]) for each in run.watch.decided] for run in (right, wrong)]
        second = told[0][1][0]
        expect(f"{one.id}: the wrong form plays {second} too, charges 3 for 2, and returns the same", told[1] == [
            (move, omitted and move != second) for move, omitted in told[0]] and (right.search.nodes, wrong.search.nodes) == (2, 3)
            and (right.value, right.variation) == (wrong.value, wrong.variation))


def evidence_map():
    """The map as it is, and altered one row at a time."""
    entries, accepted, tried = rows(HERE / "coverage.tsv"), [], Counter()
    expect(f"coverage.tsv holds, {len(entries)} rows", not coverage.problems(entries))

    def alter(what, number, changed=None, selected=coverage.selected):
        """The map with one row changed or dropped, or with other lines for a selection."""
        wrong = entries[:number] + ([dict(entries[number], **changed)] if changed is not None else []) + entries[number + 1:]
        tried[what] += 1
        if not coverage.problems(wrong, selected):
            accepted.append(f"{what}: {entries[number]['item']}, {entries[number]['observation']}")

    def taking(selection, change):
        def other(asked):
            name, lines = coverage.selected(asked)
            return name, change(name, lines) if asked == selection else lines
        return other

    def swapped(name, lines):
        """As many rows, one of them of another case."""
        there = {coverage.named(name, line) for line in lines}
        others = [line for line in coverage.table(name) if coverage.named(name, line) not in there]
        return lines - {min(lines)} | {others[0]} if others and lines else lines

    def one_color(name, lines):
        return {line for line in lines if "-mirrored" not in coverage.named(name, line)}

    for number, entry in enumerate(entries):
        alter("a row dropped", number)
        for side in ("reads", "now"):
            selection = entry[side].removeprefix("same-rows ")
            if selection.startswith("none: ") or selection in ("unchanged", "laid-over"):
                continue
            name, lines = coverage.selected(selection)
            for what, change in (("a row taken for another", swapped), ("the mirrors dropped", one_color)):
                if change(name, lines) != lines:
                    alter(what, number, {}, taking(selection, change))
        if entry["reader"] in coverage.READERS:
            alter("a test under another name", number, dict(reader=entry["reader"] + "_again"))
        if entry["item"] in ("test 1", "test 2"):
            name, asked = entry["reads"].split()
            alter("the rows of the other test", number, dict(reads=f"{name} reduces={'yes' if asked == 'reduces=no' else 'no'}"))
            if coverage.selected(name) != coverage.selected(entry["reads"]):  # Every row of below-null.tsv is of test 1.
                alter("the rows of both tests", number, dict(reads=name))
        for old, new in (("id=control|control-mirrored", "id=control-deeper|control-deeper-mirrored"),
                         ("id=king-same-without-earlier-positions*", "id=king-repeated-across*"),
                         ("form=killer-of-the-ply", "form=killer-of-the-next-ply"),
                         ("search=keeps-earlier-and-switched", "search=keeps-earlier")):
            if old in f"{entry['reads']} {entry['now']}".split():
                alter("another case or form", number, {side: entry[side].replace(old, new) for side in ("reads", "now")})
    expect("coverage.py refuses " + ", ".join(f"{what} {count} times" for what, count in tried.items())
           + "".join(f"\n  not {each}" for each in accepted), not accepted)


if __name__ == "__main__":
    for row in rows(HERE / "corpus.tsv"):
        corpus_row(row)
    expect("every row of corpus.tsv by plain.py", True)
    overlay()
    altered_rows()
    wrong_outcomes()
    killers()
    caller_lengths()
    evidence_map()
    engine = witness.Engine(sys.argv[1])
    first_move_mated(engine)
    positions, moves = engine_agrees(engine)
    expect(f"Stockfish agrees on {moves} moves of {positions} positions", moves)
