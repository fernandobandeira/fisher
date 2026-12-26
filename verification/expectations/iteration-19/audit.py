"""Which shipped selective questions reach a reduction, and whether their
answers stand. Writes audit.tsv (direct questions), audit-roots.tsv (searches
from a root), audit-reads.tsv (fisher-wrmg), audit-sessions.tsv (UCI sessions)
and audit-totals.tsv.

Every question is asked as the shipped tests ask it: the same position, earlier
positions, ply, remaining depth and window, an empty table of 4096 entries (or
what the test puts in it), no killer moves and no history. model.py plays it in
its real move order, three times: the exact search, the selective search as
shipped, and the selective search with the reduction.

    python3 audit.py [--check]
"""

from collections import Counter
import re
import sys

import chess

import model
import proof
from model import HERE, CHECKMATE, EXACT
from tables import rows, write

EXPECTATIONS = HERE.parent
STAGED = HERE.parents[1].parent / "crates/search/tests/staged"
START = chess.STARTING_FEN


def bound(text, ply):
    """A staged bound: centipawns, or `mates-in-N-plies` from the position."""
    if text.startswith("mates-in-"):
        return CHECKMATE - ply - int(text.split("-")[2])
    return int(text)


class Tally:
    """What one search did with the reduction, from its events."""

    def __init__(self):
        self.eligible = self.drawn = self.shorter = self.dismissed = self.retried = 0
        self.at_question = 0
        self.nearest, self.refusals = Counter(), None
        self.nulls, self.first_null, self.legal_plays = 0, None, 0
        self.ended = None
        self.pending = False
        self.why = Counter()
        self.question = None
        self.null_length = None

    def __call__(self, kind, facts):
        if kind == "move":
            refused = facts["refused"]
            self.pending = facts["reduced"]
            if facts["reduced"]:
                self.eligible += 1
                self.at_question += facts["ply"] - 1 == self.question
            elif self.refusals is None or len(refused) < self.refusals:
                self.refusals, self.nearest = len(refused), Counter([",".join(refused)])
            elif len(refused) == self.refusals:
                self.nearest[",".join(refused)] += 1
        elif kind == "reached" and self.pending:
            self.drawn += bool(facts["drawn"])
            self.pending = False
        elif kind == "ask":
            self.pending = False
            self.shorter += facts["attempt"] == "shorter"
        elif kind == "verdict":
            self.retried += bool(facts["why"])
            self.dismissed += not facts["why"]
            self.why.update(facts["why"])
        elif kind == "null":
            self.nulls += 1
            if facts["ply"] == self.question and self.first_null is None:
                cuts = facts["score"] >= facts["beta"] and abs(facts["score"]) <= model.ORDINARY
                self.first_null = "cuts off" if cuts else "fails"
                self.null_length = facts["length"]
        elif kind in ("table", "probe") and self.ended is None and facts["ply"] == self.question:
            self.ended = kind

    def reason(self):
        if self.eligible:
            return "-"
        if self.first_null == "cuts off":
            return "the null move cuts off"
        if self.refusals is None:
            return "no move is played"
        return "every move is refused, the nearest by " + " or ".join(sorted(self.nearest))


Asked = model.namedtuple("Asked", "answer value nodes tally search")


def seeded(board, ply, remaining, score, table):
    """The misleading exact score null_move_trial.rs leaves at the position
    after the null move."""
    move = model.legal(board)[0][0]
    stored = model.Stored(score, EXACT, False, False, board.halfmove_clock, 0)
    table.put(board, model.Entry(move, remaining, stored))


def ask(board, earlier, ply, remaining, alpha, beta, below=False, form="reduced", seed=None, tables=None,
        killer_plies=None):
    """One question as null_move_trial.rs asks it: the draws first, then the
    position. `form` is exact, shipped or reduced."""
    table = model.Table(4096)
    if seed:
        seed(table)
    search = model.Search(model.Memory(table), selective=form != "exact", reduce=form == "reduced", tables=tables,
                          killer_plies=killer_plies or ply + remaining + 1)
    tally = Tally()
    tally.question = ply
    search.watch = tally
    search.below_null = below
    search.path = list(earlier)
    drawn = search.draw(board, ply) if ply else None
    if drawn:
        value = model.Value(0, 0, drawn)
        tally.ended = "a draw"
    else:
        value, _ = model.direct(search, board, ply, remaining, alpha, beta, earlier)
    answer = "at least" if value.score >= beta else "below" if value.score <= alpha else str(value.score)
    return Asked(answer, value, search.nodes, tally, search)


def board_of(case):
    if case.get("start", "-") != "-" and "earlier-moves" in case:
        board, earlier = model.game(case["start"], case["earlier-moves"].split())
        if board.fen(en_passant="fen") != case["fen"] and board.fen() != case["fen"]:
            raise ValueError(f"{case['id']}: {board.fen()} is not {case['fen']}")
        return board, earlier
    if "played-move" in case:
        board, earlier = model.game(case["start"], [case["played-move"]])
        return board, earlier
    return chess.Board(case["fen"]), []


COLUMNS = ("source id pieces ply remaining alpha beta staged shipped reduced staged-null null eligible drawn shorter "
           "dismissed retried retried-for at-the-question unreachable-because staged-length length stands").split()


def audited(source, case, staged, ply, remaining, alpha, beta, null="-", lengths=None, below=False, seed=None,
            tables=None, killer_plies=None):
    board, earlier = board_of(case)
    asked = {form: ask(board, earlier, ply, remaining, alpha, beta, below, form, seed, tables, killer_plies)
             for form in ("shipped", "reduced")}
    shipped, reduced = asked["shipped"], asked["reduced"]
    tally = reduced.tally
    least, most = lengths or (0, 255)
    if staged == "either":  # A mate after the null move is refused, an ordinary score cuts off.
        staged = "at least" if tally.first_null == "cuts off" else "below"
    stands = (reduced.answer == staged or staged == "-") and least <= reduced.value.length <= most
    if null != "-":
        stands = stands and (tally.first_null or "not tried") == null
    agrees = shipped.answer == staged or staged == "-"
    if not agrees:
        raise ValueError(f"{source} {case['id']}: the shipped form answers {shipped.answer}, not {staged}")
    because = f"{tally.ended} ends it" if tally.ended and not tally.eligible else tally.reason()
    return dict(zip(COLUMNS, map(str, (
        source, case["id"], chess.popcount(board.occupied), ply, remaining, alpha, beta, staged, shipped.answer,
        reduced.answer, null, tally.first_null or "not tried", tally.eligible, tally.drawn, tally.shorter,
        tally.dismissed, tally.retried, ",".join(sorted(tally.why)) or "-", tally.at_question, because,
        f"{least}..{most}" if lengths else "-", reduced.value.length, "yes" if stands else "NO"))))


def questions():
    """Every direct selective question of the shipped tests with more than
    seven pieces, once per call."""
    iteration = EXPECTATIONS / "iteration-18"
    cutoff = rows(iteration / "cutoff.tsv")
    tables = model.Tables(HERE.parents[1] / "fixtures/syzygy")

    def cut(source, case, **changes):
        ply = changes.pop("ply", int(case["ply"]))
        return audited(source, case, case["selective-search"], ply, int(case["remaining"]),
                       bound(case["alpha"], ply), bound(case["beta"], ply), case["null-move"],
                       below=changes.pop("below", case["below-a-null-move"] == "yes"), **changes)

    for case in cutoff:
        yield cut("cutoff.tsv", case)
    for name in ("repeated-across-long", "restored-history"):
        for case in rows(STAGED / f"iteration_18/{name}.tsv"):
            yield cut(name + ".tsv", case)
    for case in cutoff:
        if case["id"] in ("control", "control-mirrored"):
            yield cut("cutoff.tsv, tables loaded", case, tables=tables)
        if case["id"].startswith("control-tried-and-failed"):
            after = chess.Board(case["after-null-move"])
            yield cut("cutoff.tsv, a score left after the null move", case,
                      seed=lambda table: seeded(after, 1, int(case["remaining"]) - 3, -500, table))
        if case["id"].startswith("third-occurrence"):
            ply = len(case["earlier-moves"].split())
            yield audited("cutoff.tsv, third occurrence below a null move", case, "below", ply,
                          int(case["remaining"]), int(case["alpha"]), int(case["beta"]), below=True)
            moves = case["earlier-moves"].split()[:4]
            second = dict(case, **{"earlier-moves": " ".join(moves)})
            second["fen"] = model.game(case["start"], moves)[0].fen()
            for below in (False, True):
                yield audited("cutoff.tsv, second occurrence at ply 5", second, "-", 5, int(case["remaining"]),
                              int(case["alpha"]), int(case["beta"]), below=below)
        if case["id"] in ("less-3-not-2", "no-second-null-move-after-a-reply"):
            yield cut("cutoff.tsv, principal variation search below a null move", case)
    windows = {case["id"] for case in rows(STAGED / "search_mode/null-window.tsv")}
    for case in cutoff:
        if case["id"] in windows:
            yield cut("null-window.tsv", case, killer_plies=int(case["ply"]) + int(case["remaining"]))
    for name, ends in (("failed-trial", "plies"), ("legal-dependency", None)):
        for case in rows(STAGED / f"iteration_18/{name}.tsv"):
            lengths = (int(case["returned-plies"]),) * 2 if ends else (
                int(case["returned-at-least"]), int(case["returned-at-most"]))
            yield audited(name + ".tsv", case, case["selective-search"], int(case["ply"]), int(case["remaining"]),
                          int(case["alpha"]), int(case["beta"]), case["null-move"], lengths)
    for case in rows(STAGED / "search_mode/trial-repetition.tsv"):
        yield audited("trial-repetition.tsv", case, case["selective-search"], int(case["ply"]),
                      int(case["remaining"]), int(case["alpha"]), int(case["beta"]), case["null-move"],
                      killer_plies=int(case["ply"]) + int(case["remaining"]))
    for case in rows(iteration / "nodes.tsv"):
        beta = int(case["beta"])
        # A limit can only end the same search sooner, so it is asked without one.
        yield audited("nodes.tsv", dict(case, id=f"{case['id']} limit {case['node-limit']}"), "at least", 1,
                      int(case["remaining"]), beta - 1, beta, "cuts off")
    seen = set()
    for case in rows(iteration / "mate-behind-a-null-move.tsv"):
        if case["id"] not in seen:
            seen.add(case["id"])
            beta = bound(case["beta"], 1)
            yield audited("mate-behind-a-null-move.tsv", case, case["selective-search"], 1, 5, beta - 1, beta)


ROOT_COLUMNS = ("source id pieces command requested depth nodes eligible drawn shorter dismissed retried retried-for "
                "unreachable-because expected found stands").split()
HASH_16 = 4 * (16 * 2**20 // (4 * 24))  # Slots of the default table: four of 24 bytes to a cluster.


def searched(fen, last=255, requested=1, mate=None, nodes=None, eligible=(), entries=HASH_16):
    """One `go` in selective search with the reduction, and its tally."""
    board = chess.Board(fen)
    go = model.Go(board, table=model.Table(entries), requested=requested, eligible=eligible, allowance=nodes)
    tally = Tally()
    go.watch = tally
    return board, go, go.run(last, mate), tally


def rooted(source, case, command, requested, run, expected, found, stands):
    board, go, finished, tally = run
    return dict(zip(ROOT_COLUMNS, map(str, (
        source, case, chess.popcount(board.occupied), command, requested, finished[-1].depth if finished else 0,
        go.nodes, tally.eligible, tally.drawn, tally.shorter, tally.dismissed, tally.retried,
        ",".join(sorted(tally.why)) or "-", tally.reason(), expected, found, "yes" if stands else "NO"))))


def lines_of(finished):
    """Every reported line of every finished depth: depth, place, move, score."""
    return [(depth.depth, place, line.moves[0].uci(), model.reported(line.score))
            for depth in finished for place, line in enumerate(depth.lines, 1)]


def roots():
    """Every selective search from a root with more than seven pieces whose
    depth a shipped test bounds, and the forced root whose depth it does not."""
    iteration = EXPECTATIONS / "iteration-18"
    for case in rows(iteration / "cutoff.tsv"):
        if case["ply"] == "0":
            run = searched(case["fen"], int(case["remaining"]), entries=4096)
            score, beta = run[2][-1].lines[0].score, int(case["beta"])
            found = "at least" if score >= beta else "below"
            yield rooted("cutoff.tsv, the actual root", case["id"], f"depth {case['remaining']}", 1, run,
                         case["exact-search"], found, found == case["exact-search"])
    perft = [line.split(";")[0].strip() for line in open(EXPECTATIONS / "perft/perft.epd", encoding="utf-8")
             if line.strip() and not line.startswith("#")]
    for number, fen in enumerate(perft, 1):
        run = searched(fen, 5, entries=4096)
        yield rooted("perft.epd, null moves from an actual root", f"position {number}", "depth 5", 1, run,
                     "some root tries a null move", f"{run[3].nulls} null moves", len(run[2]) == 5)
    for number, fen in enumerate(perft, 1):
        run = searched(fen, 5)
        yield rooted("perft.epd, bench and go depth 5", f"position {number}", "go depth 5", 1, run,
                     "the two agree on nodes", f"{run[1].nodes} nodes by this model, not pinned", len(run[2]) == 5)
    mates = {case["id"]: case["fen"] for case in rows(iteration / "mates.tsv")}
    scores = rows(iteration / "mate-scores.tsv")
    for name, fen in mates.items():
        kept = [case for case in scores if case["id"] == name and case["holds-for"] == "both"]
        last = max(int(case["depth"]) for case in kept)
        wanted = {(int(case["depth"]), case["move"], case["score"]) for case in kept}
        requested = sum(int(case["depth"]) == last for case in kept)
        run = searched(fen, last, requested)
        got = {(depth, move, score) for depth, _, move, score in lines_of(run[2])}
        yield rooted("mate-scores.tsv, default", name, f"go depth {last}", requested, run, f"{len(wanted)} scores",
                     f"{len(wanted & got)} of {len(got)}", wanted == got)
    for case in rows(iteration / "mate-commands.tsv"):
        if case["holds-for"] != "both":
            continue
        words, fen = case["command"].split(), mates[case["id"]]
        limits = dict(zip(words[1::2], map(int, words[2::2])))
        requested = int(case["multipv"])
        run = searched(fen, limits.get("depth", 255), requested, limits.get("mate"), limits.get("nodes"))
        board, go, finished, _ = run
        lines = lines_of(finished)
        proved = all(proof.proves(board, move, score) for _, _, move, score in lines if score.startswith("mate"))
        if "mate" in limits:
            first = [(depth, score) for depth, place, _, score in lines if place == 1]

            def within(score):
                return score.startswith("mate") and abs(int(score.split()[1])) <= limits["mate"]

            stands = [depth for depth, _ in first] == list(range(1, int(case["last-depth"]) + 1))
            stands = stands and not any(within(score) for _, score in first[:-1])
            stands = stands and (first[-1][1] == case["report"] or case["report"] == "-" and not within(first[-1][1]))
            for lower in case["lower-mate"].split(",") if case["lower-mate"] != "-" else ():
                move, score = lower.split(" ", 1)
                stands = stands and any(line[0] == int(case["any-place-would-stop-at"]) and line[1] > 1
                                        and line[2:] == (move, score) for line in lines)
            expected, found = f"depth {case['last-depth']}, {case['report']}", f"depth {first[-1][0]}, {first[-1][1]}"
        else:
            stands, expected, found = go.nodes == limits["nodes"], f"{limits['nodes']} nodes", f"{go.nodes} nodes"
        found += f", {sum(line[3].startswith('mate') for line in lines)} mates proved" if proved else ", a mate unproved"
        yield rooted("mate-commands.tsv, default", case["id"], case["command"], requested, run, expected, found,
                     stands and proved)
    for source, command, options in (
            ("searchmoves-first.uci, default", "go searchmoves e2e4 depth 5", dict(eligible=("e2e4",))),
            ("go-parameters.uci, default", "go mate 1 depth 5", dict(mate=1))):
        run = searched(START, 5, **options)
        depth, _, move, score = lines_of(run[2])[-1]
        yield rooted(source, "startpos", command, 1, run, "depth 5, no mate", f"depth {depth}, {move} {score}",
                     depth == 5 and score.startswith("cp"))
    forced = "6bk/5p1p/5P1P/8/8/p1p5/P7/K7 b - - 0 1"
    run = searched(forced, 40)
    yield rooted("crates/deepening, one legal move then stalemate", "c3c2", "depth 40 of 255", 1, run,
                 "one node a depth", f"{run[1].nodes} nodes", run[1].nodes == 40)


READ_COLUMNS = ("history pieces table-reads table-writes first-reply-searches reached-only-as reductions "
                "unreachable-because").split()


def remembered():
    """fisher-wrmg: what each history is used for in one mode. A read or a
    write calls the table and searches nothing. After a refused read without
    tables, remembered_mates.rs asks one search for its first play, at
    remaining depth 1, and refuses the second play."""
    folder = EXPECTATIONS / "fisher-wrmg"
    used = {}
    for case in rows(folder / "histories.tsv"):
        moves = [word for word in (case["game"] + " " + case["path"]).split() if word != "-"]
        board, _ = model.game(case["fen"], moves)
        if board.fen() != case["current"]:
            raise ValueError(f"{case['name']}: {board.fen()} is not {case['current']}")
        used[case["name"]] = [board, 0, 0, 0, case["reach"]]
    kept = [(case["history"], "read", case["read_depth"], case["read_probing"], case["score"], case["move"])
            for case in rows(folder / "reads.tsv")]
    kept += [(case["history"], case["action"], case["depth"], "off", case["score"], case["move"])
             for case in rows(folder / "sequences.tsv")]
    kept += [(case["history"], "write", case["read_depth"], "off", "-", "-") for case in rows(folder / "reads.tsv")]
    for name, action, depth, probing, score, move in kept:
        facts = used[name]
        facts[1 if action == "read" else 2] += 1
        legal = move != "-" and chess.Move.from_uci(move) in facts[0].legal_moves
        facts[3] += action == "read" and (probing, depth, score) == ("off", "1", "-") and legal
    for name, (board, reads, writes, searches, reach) in used.items():
        yield dict(zip(READ_COLUMNS, map(str, (
            name, chess.popcount(board.occupied), reads, writes, searches, reach, 0,
            "remaining depth 1, one play allowed" if searches else "no search is asked"))))


SESSION_COLUMNS = "path class pieces command moves limit reaches-depth-5 checked-by".split()


def sessions():
    """Every `go` above seven pieces in a shipped session that no depth below
    five ends, as the default mode plays it."""
    counted = Counter()
    found = []
    for case in rows(EXPECTATIONS / "selective-search/sessions.tsv"):
        if case["class"] == "historical":
            continue
        fen, moves = START, ""
        path = HERE.parents[2] / case["path"]
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.startswith("> position"):
                parts = re.fullmatch(r"> position\s+(?:fen\s+(.*?)|startpos)(?:\s+moves\s+(.*))?\s*", line)
                if parts:
                    fen, moves = parts[1] or START, parts[2] or ""
            if not re.match(r"> go\b", line):
                continue
            counted["go"] += 1
            pieces = sum(letter.isalpha() for letter in fen.split()[0]) if fen.split() else 0
            if pieces <= 7:
                counted["seven or fewer"] += 1
                continue
            depth = re.search(r"\bdepth (\d+)", line)
            limits = set(re.findall(r"\b(nodes|movetime|infinite|ponder|mate|[wb]time)\b", line))
            if depth and int(depth[1]) < 5 or not depth and not limits - {"ponder"}:
                counted["depth 4 or less"] += 1
                continue
            nodes = re.search(r"\bnodes (\d+)", line)
            spent = re.search(r"\b(?:[wb]time|movetime) (-?\d+)", line)
            if spent and int(spent[1]) <= 10:  # The margin is 10 milliseconds.
                limit, reaches = "no time", "no"
            elif nodes and int(nodes[1]) < 80:  # Four depths play 20 root moves each before depth 5.
                limit, reaches = f"nodes {nodes[1]}", "no"
            elif depth:
                limit, reaches = f"depth {depth[1]}", "yes"
            else:
                limit, reaches = "time or stop", "perhaps"
            counted[reaches] += 1
            checked = "structural_sessions" if case["class"] == "exact" else "its literal replies, no searched depth"
            found.append(dict(zip(SESSION_COLUMNS, map(str, (
                case["path"].removeprefix("verification/expectations/"), case["class"], pieces, line[2:],
                len(moves.split()), limit, reaches, checked)))))
    return found, counted


COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by audit.py on python-chess 1.11.2, never from fisher.
README.md names the sources and says what each column means. Audited at caa096f4."""
TOTALS = ("source cases above-seven-pieces selective-searches reaching-a-reduction shorter-attempts full-attempts "
          "answers-that-change").split()


def totals(direct, searches, reads, counted):
    """Shipped cases and the searches they ask for are counted apart: one case
    can be asked twice, and one row of reads.tsv asks for no search."""
    found = []

    def total(source, cases, big, asked, chosen):
        found.append(dict(zip(TOTALS, map(str, (
            source, cases, big, asked, sum(int(row["eligible"]) > 0 for row in chosen),
            sum(int(row["shorter"]) for row in chosen), sum(int(row["retried"]) for row in chosen),
            sum(row["stands"] != "yes" for row in chosen))))))

    for table in (direct, searches):
        for source in dict.fromkeys(row["source"] for row in table):
            chosen = [row for row in table if row["source"] == source]
            cases = {row["id"] for row in chosen}
            big = {row["id"] for row in chosen if int(row["pieces"]) > 7}
            total(source, len(cases), len(big), len(chosen), chosen)
    big = [row for row in reads if int(row["pieces"]) > 7]
    asked = sum(int(row["first-reply-searches"]) for row in reads)
    total("fisher-wrmg/histories.tsv, one mode", len(reads), len(big), asked, [])
    found.append(dict(zip(TOTALS, map(str, (
        "every live session, its go commands", counted["go"], counted["go"] - counted["seven or fewer"], counted["go"],
        f"{counted['yes']} certain and {counted['perhaps']} possible", "-", "-", "-")))))
    return found


if __name__ == "__main__":
    check = "--check" in sys.argv
    direct, searches, reads = list(questions()), list(roots()), list(remembered())
    commands, counted = sessions()
    if any(row["stands"] != "yes" for row in direct + searches):
        sys.exit("an answer changes: stop and record it on fisher-d4k.3.1")
    write(HERE, "audit.tsv", COLUMNS, direct, COMMENT, check)
    write(HERE, "audit-roots.tsv", ROOT_COLUMNS, searches, COMMENT, check)
    write(HERE, "audit-reads.tsv", READ_COLUMNS, reads, COMMENT, check)
    write(HERE, "audit-sessions.tsv", SESSION_COLUMNS, commands, COMMENT, check)
    write(HERE, "audit-totals.tsv", TOTALS, totals(direct, searches, reads, counted), COMMENT, check)
