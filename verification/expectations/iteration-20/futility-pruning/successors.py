"""The rows of iterations 18 and 19 that futility pruning changes. Writes
successors.tsv, one line for each changed cell, and refusals.tsv, the play each
stop refuses before and after.

    python3 successors.py [--check]

Every value is derived twice, and the file stops where the two differ:

- played: ../../iteration-19's own scripts, unchanged, on the search of
  futility.py. They also judge every outcome written by hand there again.
- counted: the retained search is played with no pruning at all, plain.py says
  which of its plays D216 leaves out, and the numbers are counted again without
  them. The plays that stay must be the plays of the first way, one by one.
"""

from concurrent.futures import ProcessPoolExecutor
import importlib.util
import sys
import tempfile
from pathlib import Path

import futility
from futility import HERE, RETAINED, model
import plain
import delivery
import derive
import mates
import origin
import play
import questions
import unreadable
from tables import rows, write

EXPECTATIONS = RETAINED.parent
COMMENT = """\
Derived for fisher-d4k.4.1 on 2026-12-28 by successors.py on python-chess 1.11.2, never from fisher.
README.md says how a reader lays these cells over the retained tables."""
SUCCESSORS = "file line row field retained successor".split()
REFUSALS = "file line row retained-play play charged position move ply remaining place retained-move retained-ply same-request".split()
# What names a row, the fields that may change, and how many rows change.
CHANGED = {
    "iteration-19/effects.tsv": (("id",), {"nodes"}, 166),
    "iteration-19/moves.tsv": (("id", "place", "move"), {"plays"}, 676),
    "iteration-19/stops.tsv": (("id", "refused-play"), {"refused-play", "charged"}, 51),
    "iteration-19/unreadable.tsv": (("id", "tables"), {"charged"}, 34),
    "iteration-19/delivery.tsv": (("name",), {"go", "refused-play", "refused-move", "refused-ply", "last-reported-nodes",
                                              "nodes"}, 20),
    "iteration-19/below-null.tsv": (("id",), set(), 0),
    "iteration-19/origin.tsv": (("id",), set(), 0),
    "iteration-19/origin-trace.tsv": (("id",), set(), 0),
}
NODES = "iteration-18/nodes.tsv"
JOBS = 6  # Processes at once.


def texts(found):
    return [{name: str(value) for name, value in row.items()} for row in found]


class Trace:
    """Every play of a search in order. In the retained search it also says which
    plays D216 leaves out: those must play nothing themselves, or a count without
    them would not do."""

    def __init__(self, selective, judges):
        self.selective, self.judges, self.at, self.place, self.plays = selective, judges, {}, None, []
        self.depth, self.moves, self.below_null = 0, [], False
        self.within = None  # The depth of the search of a reply that is left out.

    def __call__(self, kind, facts):
        if kind == "order":
            # Any later search at this ply has ended before its next move is played.
            self.at[facts["ply"]] = facts["remaining"], *facts["window"]
            if not self.depth and facts["below_null"] == self.below_null:
                self.moves = []
        elif kind == "move":
            self.place = facts["place"]
        elif kind == "play":
            fen, move, ply = facts["board"].fen(), facts["move"].uci(), facts["ply"]
            out = self.judges and self.place is not None and plain.omits(
                fen, move, self.place == 1, self.selective, ply - 1, *self.at[ply - 1])
            if self.within is not None:
                raise ValueError(f"a play left out has a play below it: {fen} {move}")
            ordered = (self.at[ply - 1][0], self.place) if self.place is not None else ("past the horizon", "-")
            self.plays.append((fen, move, ply, out, *ordered))
            self.asks = True
            if not self.depth:
                self.moves.append([[len(self.plays) - 1, len(self.plays)]])
            self.place = None
        elif kind == "ask":
            self.depth += 1
            if self.asks and self.plays[-1][3]:
                self.within = self.depth
            self.asks = False
            if self.depth == 1 and facts["attempt"] in ("full", "wide"):
                self.moves[-1].append([len(self.plays), len(self.plays)])
        elif kind == "answer":
            if self.within == self.depth:
                self.within = None
            self.depth -= 1
            if not self.depth:
                self.moves[-1][-1][1] = len(self.plays)

    def new(self, number):
        """How many of the first `number` plays stay."""
        return sum(not entry[3] for entry in self.plays[:number])

    def stays(self, number):
        """The last play up to `number` that stays."""
        while self.plays[number - 1][3]:
            number -= 1
        return number

    def kept(self):
        return [entry[:3] for entry in self.plays if not entry[3]]


def question_trace(question, tables, judges):
    """One direct question, asked of whichever search is installed."""
    board, earlier = model.game(question.start, question.moves)
    search = model.Search(play.remembered(question, board, earlier), selective=question.selective,
                          tables=tables if question.tables else None, killer_plies=question.ply + question.remaining + 1)
    search.below_null = question.below_null
    search.watch = trace = Trace(question.selective, judges)
    trace.below_null = question.below_null
    try:
        model.direct(search, board, question.ply, question.remaining, question.beta - question.width, question.beta,
                     earlier, tuple(map(futility.chess.Move.from_uci, question.previous)))
    except model.BrokenTable:
        pass
    return trace


def go_trace(fen, judges):
    go = model.Go(futility.chess.Board(fen), table=model.Table(delivery.HASH_16))
    go.watch = trace = Trace(True, judges)
    go.run(delivery.LAST)
    return trace


def traces(folder, judges, part):
    """The plays of what one part of the audited tables asks, by table and row."""
    held, found = model.Tables(*origin.DIRECTORIES), {}
    if part == "direct":
        for question in questions.every():
            found["direct", question.id] = question_trace(question, held, judges)
        for question, copy, _ in unreadable.cases():
            directories = [Path(folder) / copy] if copy in unreadable.MISSING else [*origin.DIRECTORIES]
            if copy not in unreadable.MISSING and copy != "none":
                directories.append(Path(folder) / copy if copy == unreadable.PREPARED else origin.FIXTURES / copy)
            found[copy, question.id] = question_trace(question, unreadable.Reader(*directories), judges)
    for name, _, fen in mates.roots():
        if name == part:
            found["go", name] = go_trace(fen, judges)
    return found


def counted(retained, plays):
    """The retained rows, counted again without the plays D216 leaves out, and
    for each stop its retained play and the one that takes its place."""
    found = {name: [dict(row) for row in told] for name, told in retained.items()}
    stopped = {"iteration-19/stops.tsv": [], "iteration-19/delivery.tsv": []}
    for row in found["iteration-19/effects.tsv"]:
        trace = plays["direct", row["id"]]
        row["nodes"] = str(trace.new(len(trace.plays)))
    for row in found["iteration-19/moves.tsv"]:
        trace = plays["direct", row["id"]]
        row["plays"] = " then ".join(str(trace.new(last) - trace.new(first))
                                     for first, last in trace.moves[int(row["place"]) - 1])
    for row in found["iteration-19/unreadable.tsv"]:
        trace = plays[row["tables"], row["id"]]
        row["charged"] = str(trace.new(len(trace.plays)))
    for row in found["iteration-19/stops.tsv"]:
        trace, old = plays["direct", row["id"]], int(row["refused-play"])
        ends = old > len(trace.plays)
        stays = old if ends else trace.stays(old)
        new = trace.new(len(trace.plays)) + 1 if ends else trace.new(stays)
        stopped["iteration-19/stops.tsv"].append((trace, None if ends else old, None if ends else stays, new))
        row["refused-play"], row["charged"] = str(new), str(new - 1)
    for row in found["iteration-19/delivery.tsv"]:
        trace, old = plays["go", row["root"]], int(row["refused-play"])
        stays = trace.stays(old)
        new = trace.new(stays)
        stopped["iteration-19/delivery.tsv"].append((trace, old, stays, new))
        _, move, ply, *_ = trace.plays[stays - 1]
        row |= {"refused-play": str(new), "go": f"go nodes {new - 1}", "nodes": str(new - 1), "refused-move": move,
                "refused-ply": str(ply), "last-reported-nodes": str(trace.new(int(row["last-reported-nodes"])))}
    return found, stopped


def direct_tables():
    """iteration 19's direct tables, as its own scripts write them."""
    held = model.Tables(*origin.DIRECTORIES)
    found = {f"iteration-19/{name}.tsv": [] for name in ("effects", "moves", "below-null", "stops")}
    for asked in derive.play_all(held):
        wrong = play.differences(asked)
        if wrong:
            raise ValueError(f"{asked.question.id}: an outcome written by hand no longer holds: {wrong}")
        found["iteration-19/effects.tsv"].append(derive.effects(asked))
        found["iteration-19/moves.tsv"] += derive.moved(asked)
        found["iteration-19/below-null.tsv"] += derive.guarded(asked)
        if asked.question.id.removesuffix("-mirrored") in derive.STOPPED:
            found["iteration-19/stops.tsv"] += derive.stops(asked.question, held)
    return found


def table_tables(folder):
    """The tables that need tablebases, the same way."""
    told, traced = origin.derive(model.Tables(*origin.DIRECTORIES))
    origin.holds(told)
    return {"iteration-19/unreadable.tsv": [row for row, _ in unreadable.rows(folder)],
            "iteration-19/origin.tsv": told, "iteration-19/origin-trace.tsv": traced}


def delivered(root):
    """The rows of delivery.tsv for one root, the same way."""
    delivery.roots = lambda: (row for row in mates.roots() if row[0] == root)
    return list(delivery.derive())


def with_the_rule(job, *arguments):
    """Runs a job on the search of futility.py, in a process of its own."""
    futility.installed()
    return job(*arguments)


def iteration_18():
    """That iteration's derive.py, whose name another folder here has too."""
    spec = importlib.util.spec_from_file_location("iteration_18_derive", EXPECTATIONS / "iteration-18/derive.py")
    earlier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(earlier)
    return earlier


def walked(earlier, row, after, moves, limit):
    """The columns of nodes.tsv that depend on the limit, by that file's walk."""
    names, right = ("nodes", "finishes", "deepest-ply"), None
    for wrong, how in earlier.COUNTED.items():
        entered, ends, deepest = earlier.walk(after, moves, limit, *how)
        values = str(entered), earlier.YES[ends], f"+{deepest}"
        right = right or values
        row |= {name if wrong == "right" else f"{wrong}-{name}": value for name, value in zip(names, values)}
        if wrong != "right":
            row[f"{wrong}-shows-in"] = ",".join(name for name, one, two in zip(names, right, values) if one != two) or "-"
    return row


def null_replies(told):
    """../../iteration-18/nodes.tsv for the ten replies, by that file's own walk.
    One reply is played whichever comes first, because plain.py leaves out each of
    the ten wherever it is not the first. The two rows with a limit of 0 stop
    before any reply and stay as they are (D218)."""
    earlier, found = iteration_18(), []
    for row in told:
        board, remaining, beta = futility.chess.Board(row["fen"]), int(row["remaining"]), int(row["beta"])
        after, moves = earlier.replies(row["id"], board, remaining, beta)
        out = [move for move in moves if plain.omits(after.fen(), move.uci(), False, True, 1, 1, -beta, 1 - beta)]
        if out not in ([], moves) or bool(out) != row["id"].startswith("ten-replies"):
            raise ValueError(f"{row['id']}: the count would depend on the order")
        moves = moves[:1] if out else moves
        limit = None if row["node-limit"] == "none" else int(row["node-limit"])
        search = model.Search(model.Memory(model.Table(4096)), allowance=limit)
        search.watch = trace = Trace(True, False)
        try:
            finishes = model.direct(search, board, 1, remaining, beta - 1, beta)[0].score == beta
        except model.Refused:
            finishes = False
        row = walked(earlier, dict(row) if limit == 0 else dict(row, replies=str(len(moves))), after, moves, limit)
        if (str(len(trace.plays)), earlier.YES[finishes]) != (row["nodes"], row["finishes"]):
            raise ValueError(f"{row['id']}, limit {limit}: {trace.plays} and {row}")
        found.append(row)
    return found


def cutoffs():
    """../../iteration-18/cutoff.tsv asked again. No answer of it may change."""
    def number(text):
        """A mate is written as its distance from the position, which is at `ply`."""
        kind, *rest = text.rsplit("-in-", 1)
        return int(text) if not rest else (model.CHECKMATE - ply - int(rest[0].split("-")[0])) * (1 if kind == "mates" else -1)

    checked = 0
    for row in rows(EXPECTATIONS / "iteration-18/cutoff.tsv"):
        moves, ply, told = row["earlier-moves"].split() if row["start"] != "-" else [], int(row["ply"]), []
        board, earlier = model.game(row["start"] if moves else row["fen"], moves)
        alpha, beta = number(row["alpha"]), number(row["beta"])
        search = model.Search(model.Memory(model.Table(4096)))
        search.path = list(earlier)
        if ply and search.draw(board, 0):
            score = 0  # The caller scores a draw by rule and asks no search.
        else:
            search.below_null = row["below-a-null-move"] == "yes"
            search.watch = lambda kind, facts: told.append(
                (facts["ply"], facts["score"] >= facts["beta"] and abs(facts["score"]) <= model.ORDINARY)) \
                if kind == "null" else None
            score = model.direct(search, board, ply, int(row["remaining"]), alpha, beta, earlier)[0].score
        answer = "at least" if score >= beta else "below" if score <= alpha else str(score)
        null = [cuts for at, cuts in told if at == ply][-1:]
        tried = "cuts off" if null == [True] else "fails" if null else "not tried"
        if (answer, tried) != (row["selective-search"], row["null-move"]):
            raise ValueError(f"cutoff.tsv {row['id']}: {answer}, {tried}")
        checked += 1
    return checked


def numbered(name):
    """The line of each row of a retained table."""
    lines = (EXPECTATIONS / name).read_text(encoding="utf-8").splitlines()
    return [number for number, line in enumerate(lines, 1) if line.strip() and not line.startswith("#")][1:]


def cells(name, names, fields, count, old, new):
    """One line for each cell that differs, and nothing outside `fields`."""
    if len(old) != len(new):
        raise ValueError(f"{name}: {len(old)} rows became {len(new)}")
    changed = 0
    for line, was, now in zip(numbered(name), old, new, strict=True):
        differ = [field for field in was if was[field] != now[field]]
        if not set(differ) <= fields:
            raise ValueError(f"{name}:{line}: {differ}")
        changed += bool(differ)
        for field in differ:
            yield dict(file=name, line=line, row=" ".join(was[key] for key in names), field=field, retained=was[field],
                       successor=now[field])
    if changed != count:
        raise ValueError(f"{name}: {changed} rows change, not {count}")


def refusals(stopped, retained, plays):
    """The play each stop refuses before and after, as a caller sees the request."""
    for name, told in stopped.items():
        key = CHANGED[name][0]
        for line, row, (trace, old, stays, new) in zip(numbered(name), retained[name], told, strict=True):
            was = trace.plays[old - 1] if old else ("-",) * 3
            now = trace.plays[stays - 1] if stays else ("nothing: the search finishes", "-", "-", False, "-", "-")
            yield dict(zip(REFUSALS, map(str, (
                name, line, " ".join(row[field] for field in key), row["refused-play"], new, new - 1, *now[:3], *now[4:], was[1], was[2],
                "yes" if was[:3] == now[:3] or not old else "no"))))


def main(check):
    retained = {name: rows(EXPECTATIONS / name) for name in CHANGED}
    deep = [name for name, *_ in mates.roots() if name.removesuffix("-mirrored") in delivery.CHOSEN]
    with tempfile.TemporaryDirectory() as folder, ProcessPoolExecutor(JOBS) as pool:
        unreadable.prepare(folder)
        # The retained search runs in processes that never install the rule.
        plain_ones = [pool.submit(traces, folder, True, part) for part in ("direct", *deep)]
        before = {name: trace for job in plain_ones for name, trace in job.result().items()}
    with tempfile.TemporaryDirectory() as folder, ProcessPoolExecutor(JOBS) as pool:
        unreadable.prepare(folder)
        ruled = [pool.submit(with_the_rule, traces, folder, False, part) for part in ("direct", *deep)]
        told = [pool.submit(with_the_rule, direct_tables), pool.submit(with_the_rule, table_tables, folder)]
        stops = [pool.submit(with_the_rule, delivered, root) for root in deep]
        after = {name: trace for job in ruled for name, trace in job.result().items()}
        first = {name: texts(found) for job in told for name, found in job.result().items()}
        first["iteration-19/delivery.tsv"] = [row for job in stops for row in job.result()]
    for name, trace in before.items():
        if trace.kept() != after[name].kept():
            raise ValueError(f"{name}: the plays that stay are not the plays of the rule")
    second, stopped = counted(retained, before)
    futility.installed()
    for name in CHANGED:
        if first[name] != second[name]:
            wrong = next((one, two) for one, two in zip(first[name], second[name]) if one != two)
            raise ValueError(f"{name}: the two ways differ: {wrong}")
    found = [cell for name, (names, fields, count) in CHANGED.items()
             for cell in cells(name, names, fields, count, retained[name], first[name])]
    told = rows(EXPECTATIONS / NODES)
    found += cells(NODES, ("id", "node-limit"), set(told[0]) - {"id", "fen", "remaining", "beta", "after-null-move", "node-limit"},
                   24, told, null_replies(told))
    write(HERE, "successors.tsv", SUCCESSORS, texts(found), COMMENT, check)
    write(HERE, "refusals.tsv", REFUSALS, list(refusals(stopped, retained, before)), COMMENT, check)
    out = sum(entry[3] for trace in before.values() for entry in trace.plays)
    print(f"{len({(cell['file'], cell['line']) for cell in found})} rows change; {len(before)} searches, {out} plays left "
          f"out, every other play the same; {cutoffs()} rows of iteration 18's cutoff.tsv answer as before")


if __name__ == "__main__":
    main("--check" in sys.argv)
