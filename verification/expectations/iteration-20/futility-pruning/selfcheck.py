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
- coverage.py refuses the map with any row dropped, told twice, or put in the place
  of another of its item, under its own name or that one's. It refuses each row
  under every other reader. It refuses each selection with a row missing, with
  another row or a repeated one in its place, and without the mirrors, and four
  selections of another limit or form that an earlier version accepted.
- standing.py stops where an answer is not the one the shipped tests assert:
  the return of a draw, the score of a cutoff and the score behind a refused mate.
"""

from collections import Counter
import sys

import chess

import futility
from futility import HERE
import cases
import coverage
import plain
import standing  # Before witness, for the same reason as successors.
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
    parents = [row["fen"] for row in rows(HERE / "nodes.tsv") if row["node-limit"] == "none"]
    expect("the four questions of the killer moves have a legal move to hand on as the previous variation",
           len(parents) == 4 and all(any(chess.Board(fen).legal_moves) for fen in parents))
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


# Selections of the same table that an earlier version took: another limit, fewer limits, or another way to search.
TAKEN_BEFORE = {("test 10", "new questions"): "nodes.tsv node-limit=0", ("E2", "event, new"): "nodes.tsv node-limit=0",
                ("T1", "refused replies"): "nodes.tsv node-limit!=0|1|2",
                ("L1", "earlier and switched"): "repetitions.tsv id=king-repeated-across-long* search=right"}


def evidence_map():
    """The map as it is, and altered one thing at a time."""
    entries, accepted, tried = rows(HERE / "coverage.tsv"), [], Counter()
    expect(f"coverage.tsv holds, {len(entries)} rows", not coverage.problems(entries))

    def alter(what, entry, found):
        tried[what] += 1
        if not found:
            accepted.append(f"{what}: {entry['item']}, {entry['obligation']}")

    def alone(entry, selected=coverage.selected):
        """What is wrong with one row by itself."""
        return next(coverage.judged(entry, selected, {}, {}), None)

    def taking(selection, lines):
        def other(asked):
            name, found = coverage.selected(asked)
            return name, lines if asked == selection else found
        return other

    def others(name, lines):
        """As many or fewer rows: one missing, and in its place another of its case, one of another case, or one that is there."""
        told, table = set(lines), coverage.table(name)
        spare = [line for line in table if line not in told]
        cases = {line: coverage.named(name, line) for line in table}
        few = lines if len(lines) <= 100 else {cases[line]: line for line in lines}.values()
        for line in few:
            rest = [each for each in lines if each != line]
            yield "a row missing", rest
            for what, there in (("another row of its case for one", [each for each in spare if cases[each] == cases[line]]),
                                ("a row of another case for one", [each for each in spare if cases[each] != cases[line]]), ("a row repeated for one", rest)):
                if there:
                    yield what, [*rest, there[0]]
        plain_names = [line for line in lines if "-mirrored" not in cases[line]]
        if plain_names != lines:
            yield "the mirrors dropped", plain_names

    readers = dict.fromkeys(entry["reader"] for entry in entries)
    for number, entry in enumerate(entries):
        own = {field: entry[field] for field in ("item", "obligation")}
        alter("a row dropped", entry, coverage.problems(entries[:number] + entries[number + 1:]))
        alter("a row told twice", entry, coverage.problems([*entries, entry]))
        for other in entries:
            if other is not entry and other["item"] == entry["item"]:
                for what, wrong in (("a row of its item for another", other), ("the same under the other's name", other | own)):
                    alter(what, entry, coverage.problems(entries[:number] + [wrong] + entries[number + 1:]))
        for reader in readers:
            if reader != entry["reader"]:
                alter("another reader", entry, alone(entry | {"reader": reader}))
        for side in ("reads", "now"):
            selection = entry[side].removeprefix("same-rows ")
            if selection.startswith("none: ") or selection in ("unchanged", "laid-over"):
                continue
            name, lines = coverage.selected(selection)
            if side == "now":  # Without the rows that `same-rows` drops, which no change of theirs would show.
                name, lines = coverage.shown_by(entry, *coverage.selected(entry["reads"]))
            for what, wrong in others(name, lines):
                alter(what, entry, alone(entry, taking(selection, wrong)))
        if tuple(own.values()) in TAKEN_BEFORE:
            now = TAKEN_BEFORE[tuple(own.values())]
            count = str(len(coverage.selected(now)[1]))
            alter("a selection taken before", entry, alone(entry | {"now": now, "rows-now": count, "refuses": "right"
                                                                    if "search=right" in now else entry["refuses"]}))
    expect("coverage.py refuses " + ", ".join(f"{what} {count} times" for what, count in tried.items())
           + "".join(f"\n  not {each}" for each in accepted), not accepted and tried["a selection taken before"] == len(TAKEN_BEFORE))


def standing_answers():
    """What standing.py compares beyond audit.py, and each of those answers altered."""
    audit, compares, found, accepted, tried = standing.audit, standing.against, [], [], Counter()
    futility.model.Search, audit.ordered = standing.Counted, lambda case: ()

    def kept_too(*answer):
        found.append(answer)
        return compares(*answer)

    standing.against = kept_too
    asked = list(standing.direct())
    kinds = Counter(row["compared"] for row in asked)
    expect(f"standing.py compares the return of {kinds['draw']} draws, the score of {kinds['cutoff']} cutoffs and the score behind a null "
           f"move in {kinds['mate']} questions, of {len(asked)}", all(row["stands"] == "yes" for row in asked))
    for source, case, answer, nulls in found:
        kind, _ = compares(source, case, answer, nulls)
        if not kind:
            continue
        score, beta = answer.value.score, audit.bound(case["beta"], 1)

        def valued(**changes):
            return answer._replace(value=answer.value._replace(**changes)), nulls

        for what, wrong in {
                "draw": lambda: (("another score", valued(score=1)), ("another origin", valued(origin=futility.model.EVALUATION)),
                         ("a play", (answer._replace(nodes=1), nulls)), ("a null move", (answer, [{"score": 145}]))),
                "cutoff": lambda: (("a score one higher", valued(score=score + 1)), ("a score one lower", valued(score=score - 1))),
                "mate": lambda: (("another score behind it", (answer, [{"score": nulls[0]["score"] + 1}])),
                         ("no null move", (answer, [])), ("the other side of beta", valued(score=beta - 1 if score == beta else beta)))}[kind]():
            tried[f"{kind}, {what}"] += 1
            if compares(source, case, *wrong)[1]:
                accepted.append(f"{source}, {case['id']}: {kind}, {what}")
    expect("standing.py refuses " + ", ".join(f"{what} {count} times" for what, count in tried.items()), tried and not accepted)

    ask = audit.ask

    def evaluated(board, earlier, ply, *rest, watch=None, **more):
        """At ply 5 an evaluation of 145 and a null move that cuts off, in place of the draw."""
        answer = ask(board, earlier, ply, *rest, watch=watch, **more)
        if ply != 5:
            return answer
        answer.tally.first_null = "cuts off"
        return answer._replace(answer="at least", value=futility.model.Value(145, 0, futility.model.EVALUATION))

    def second():
        return [row["stands"] for row in standing.direct(lambda row: row.get("id", "").startswith("third-occurrence")) if row["ply"] == "5"]

    try:
        audit.ask = evaluated
        standing.against = lambda *answer: (None, True)
        expect("audit.py alone accepts 145 and a null move that cuts off for the four second occurrences", second() == ["yes"] * 4)
        standing.against = compares
        refuses("the same four in standing.py", second)
    finally:
        audit.ask, standing.against = ask, compares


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
    standing_answers()
