"""Which shipped selective questions reach a reduction, and whether their
answers stand. Writes audit.tsv (direct questions), audit-roots.tsv (searches
from a root), audit-others.tsv (searches that cannot reduce, by reading),
audit-reads.tsv (fisher-wrmg), audit-sessions.tsv (UCI sessions) and
audit-totals.tsv.

A row of audit.tsv is one call as the shipped test makes it: the same position,
earlier positions, ply, remaining depth, window and play limit, an empty table
of 4096 entries (or what the test puts in it), and no killer moves, history or
previous variation unless the test gives some. model.py plays it in its real
move order twice: the selective search as shipped, and with the reduction.

Four things are counted apart. A move is eligible when the rule searches it
shorter first. A draw ends some eligible moves before any attempt. Each other
one gets a shorter attempt, and some of those a full one.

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

    def counts(self):
        """Eligible moves, those a draw ended, and the two kinds of attempt. A
        refused play can leave one eligible move with neither."""
        left = self.eligible - self.drawn - self.shorter
        if left < 0 or left > 1 or self.dismissed + self.retried > self.shorter:
            raise ValueError(f"{self.eligible} eligible, {self.drawn} drawn, {self.shorter} shorter attempts")
        return self.eligible, self.drawn, self.shorter, self.dismissed, self.retried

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
        killer_plies=None, limit=None, previous=(), killers=None, watch=None):
    """One question as null_move_trial.rs asks it: the draws first, then the
    position. `form` is exact, shipped or reduced."""
    table = model.Table(4096)
    if seed:
        seed(table)
    search = model.Search(model.Memory(table, killers), selective=form != "exact", reduce=form == "reduced",
                          tables=tables, killer_plies=killer_plies or ply + remaining + 1, allowance=limit)
    tally = Tally()
    tally.question = ply
    search.watch = tally if watch is None else lambda kind, facts: (tally(kind, facts), watch(kind, facts))
    search.below_null = below
    search.path = list(earlier)
    drawn = search.draw(board, ply) if ply else None
    if drawn:
        value = model.Value(0, 0, drawn)
        tally.ended = "a draw"
    else:
        try:
            value, _ = model.direct(search, board, ply, remaining, alpha, beta, earlier, previous)
        except model.Refused:
            return Asked("stopped", None, search.nodes, tally, search)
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


COLUMNS = ("source id question pieces ply remaining alpha beta staged shipped reduced staged-null null eligible drawn shorter "
           "dismissed retried retried-for at-the-question unreachable-because staged-length length play-limit nodes "
           "staged-nodes stands").split()
_questions = {}


def audited(source, case, staged, ply, remaining, alpha, beta, null="-", lengths=None, below=False, seed=None,
            tables=None, killer_plies=None, limit=None, previous=(), killers=None, nodes=None, deepest=None):
    """One call. `question` numbers what is asked: the same number means the
    same position, path, window, limit and memory, asked again."""
    board, earlier = board_of(case)
    # Between them the forms differ in the reduction alone.
    asked = {form: ask(board, earlier, ply, remaining, alpha, beta, below, form, seed, tables, killer_plies, limit,
                       previous, killers) for form in ("shipped", "reduced")}
    same = (board.fen(), tuple(earlier), ply, remaining, alpha, beta, below, bool(seed), bool(tables), limit,
            tuple(previous), str(killers))
    question = _questions.setdefault(same, len(_questions) + 1)
    shipped, reduced = asked["shipped"], asked["reduced"]
    tally = reduced.tally
    least, most = lengths or (0, 255)
    if staged == "either":  # A mate after the null move is refused, an ordinary score cuts off.
        staged = "at least" if tally.first_null == "cuts off" else "below"
    length = reduced.value.length if reduced.value else "-"
    stands = (reduced.answer == staged or staged == "-") and (length == "-" or least <= length <= most)
    if nodes is not None:
        stands = stands and all((form.nodes, max(form.search.deepest, ply) - ply) == (nodes, deepest)
                                for form in asked.values())
    if null != "-":
        stands = stands and (tally.first_null or "not tried") == null
    agrees = shipped.answer == staged or staged == "-"
    if not agrees:
        raise ValueError(f"{source} {case['id']}: the shipped form answers {shipped.answer}, not {staged}")
    because = f"{tally.ended} ends it" if tally.ended and not tally.eligible else tally.reason()
    return dict(zip(COLUMNS, map(str, (
        source, case["id"], question, chess.popcount(board.occupied), ply, remaining, alpha, beta, staged,
        shipped.answer, reduced.answer, null, tally.first_null or "not tried", *tally.counts(),
        ",".join(sorted(tally.why)) or "-", tally.at_question, because, f"{least}..{most}" if lengths else "-", length,
        "none" if limit is None else limit, reduced.nodes, "-" if nodes is None else nodes, "yes" if stands else "NO"))))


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
        if case["ply"] != "0":  # The two at ply 0 are asked of an actual root: roots().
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
        yield limited("nodes.tsv", case)
    for case in rows(iteration / "nodes.tsv"):
        if case["id"].startswith("ten-replies") and case["node-limit"] == "none":
            yield from ordered(case)
    seen = set()
    for case in rows(iteration / "mate-behind-a-null-move.tsv"):
        if case["id"] not in seen:
            seen.add(case["id"])
            beta = bound(case["beta"], 1)
            yield audited("mate-behind-a-null-move.tsv", case, case["selective-search"], 1, 5, beta - 1, beta)


def limited(source, case, name="", **memory):
    """A question of nodes.tsv with its own play limit. A stopped one answers
    nothing, and its plays and deepest ply are staged too."""
    beta = int(case["beta"])
    finishes, limit = case["finishes"] == "yes", case["node-limit"]
    return audited(source, dict(case, id=f"{case['id']} {name or 'limit ' + limit}"), "at least" if finishes else "stopped", 1,
                   int(case["remaining"]), beta - 1, beta, "cuts off" if finishes else "-",
                   limit=None if limit == "none" else int(limit), nodes=int(case["nodes"]),
                   deepest=int(case["deepest-ply"]), **memory)


def ordered(case):
    """The three further calls null_move_trial.rs makes to see that killer moves
    do not order the replies to a null move. Each has a previous variation, the
    first legal move, and two have a killer move: a quiet reply that comes late
    after the null move and in an ordinary exact search of that position."""
    board, after = chess.Board(case["fen"]), chess.Board(case["after-null-move"])
    beta, remaining = int(case["beta"]), int(case["remaining"])
    first = model.legal(board)[0][0]

    def replies(killers):
        found = []

        def watch(kind, facts):
            if kind == "play" and facts["ply"] == 2:
                found.append(facts["move"])

        ask(board, [], 1, remaining, beta - 1, beta, previous=(first,), killers=killers, watch=watch)
        return found

    plain, ordinary = [], []
    plain = replies(None)
    ask(after, [], 1, remaining - 3, -model.INFINITE, model.INFINITE, form="exact",
        watch=lambda kind, facts: ordinary.append(facts["move"]) if kind == "play" and facts["ply"] == 2 else None)
    later = next(move for move in reversed(plain[1:]) if move in ordinary[1:] and not after.is_zeroing(move))
    source = "nodes.tsv, killer moves within reach of a null move"
    yield limited(source, case, "previous variation", previous=(first,))
    for ply in (1, 2):
        killers = {ply: [later]}
        if replies(killers) != plain or len(plain) != int(case["replies"]):
            raise ValueError(f"{case['id']}: {later} at ply {ply} changes the replies")
        yield limited(source, case, f"killer move {later} at ply {ply}", previous=(first,), killers=killers)


ROOT_COLUMNS = ("source kind id pieces command requested asked-by calls depth nodes eligible drawn shorter dismissed "
                "retried retried-for unreachable-because expected found stands").split()
HASH_16 = 4 * (16 * 2**20 // (4 * 24))  # Slots of the default table: four of 24 bytes to a cluster.


def searched(fen, last=255, requested=1, mate=None, nodes=None, eligible=(), entries=HASH_16, selective=True, alone=False,
             table=None):
    """One `go` in selective search with the reduction, and its tally. `alone`
    searches the last depth and none before it. `table` is one kept from an
    earlier `go`."""
    board = chess.Board(fen)
    go = model.Go(board, table=table or model.Table(entries), requested=requested, eligible=eligible, allowance=nodes,
                  selective=selective)
    tally = Tally()
    go.watch = tally
    return board, go, [go.depth(last)] if alone else go.run(last, mate), tally


def proved(board, place, move, score, eligible=()):
    """Whether a reported mate holds. The side to move chooses, so a loss at the
    first place holds only when every eligible root move loses in time."""
    if place == 1 and score.startswith("mate -"):
        moves = [each.uci() for each in board.legal_moves if not eligible or each.uci() in eligible]
    else:
        moves = [move]
    return all(proof.proves(board, each, score) for each in moves)


def rooted(source, case, command, requested, run, expected, found, stands, asked_by="", calls=1, kind="shipped"):
    board, go, finished, tally = run
    return dict(zip(ROOT_COLUMNS, map(str, (
        source, kind, case, chess.popcount(board.occupied), command, requested, asked_by or source,
        calls if kind == "shipped" else "-", finished[-1].depth if finished else 0, go.nodes, *tally.counts(),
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
            run = searched(case["fen"], int(case["remaining"]), entries=4096, alone=True)
            score, beta = run[2][-1].lines[0].score, int(case["beta"])
            found = "at least" if score >= beta else "below"
            yield rooted("cutoff.tsv, the actual root", case["id"], f"depth {case['remaining']} alone", 1, run,
                         case["exact-search"], found, found == case["exact-search"], "null_move_trial.rs")
    perft = [line.split(";")[0].strip() for line in open(EXPECTATIONS / "perft/perft.epd", encoding="utf-8")
             if line.strip() and not line.startswith("#")]
    tried = [(searched(fen, 5, entries=4096), searched(fen, 5, entries=4096, selective=False)) for fen in perft]
    some = any(run[3].nulls for run, _ in tried)
    for number, (run, plain) in enumerate(tried, 1):
        yield rooted("perft.epd, null moves from an actual root", f"position {number}", "depths 1 to 5", 1, run,
                     "a null move from some root, and none in the exact search",
                     f"{run[3].nulls} null moves, {plain[3].nulls} in the exact search",
                     len(run[2]) == 5 and some and not plain[3].nulls, "null_move_trial.rs")
    for number, fen in enumerate(perft, 1):
        run = searched(fen, 5)
        yield rooted("perft.epd, bench and go depth 5", f"position {number}", "go depth 5", 1, run,
                     "the two agree on nodes", f"{run[1].nodes} nodes by this model, not pinned", len(run[2]) == 5,
                     "bench/tests/signature.rs, fisher/tests/bench.rs twice, fisher/tests/transcripts.rs twice"
                     + ", and bench.rs once until its first line" * (number == 1), 5 + (number == 1))
    mates = {case["id"]: case["fen"] for case in rows(iteration / "mates.tsv")}
    scores = rows(iteration / "mate-scores.tsv")
    for name, fen in mates.items():
        kept = [case for case in scores if case["id"] == name and case["holds-for"] == "both"]
        last = max(int(case["depth"]) for case in kept)
        wanted = {(int(case["depth"]), case["move"], case["score"]) for case in kept}
        requested = sum(int(case["depth"]) == last for case in kept)
        run = searched(fen, last, requested)
        lines = lines_of(run[2])
        got = {(depth, move, score) for depth, _, move, score in lines}
        holds = all(proved(run[0], place, move, score) for _, place, move, score in lines if score.startswith("mate"))
        yield rooted("mate-scores.tsv, default", name, f"go depth {last}", requested, run, f"{len(wanted)} scores",
                     f"{len(wanted & got)} of {len(got)}", wanted == got and holds, "fisher/tests/transcripts.rs")
    for case in rows(iteration / "mate-commands.tsv"):
        if case["holds-for"] != "both":
            continue
        words, fen = case["command"].split(), mates[case["id"]]
        limits = dict(zip(words[1::2], map(int, words[2::2])))
        requested = int(case["multipv"])
        run = searched(fen, limits.get("depth", 255), requested, limits.get("mate"), limits.get("nodes"))
        board, go, finished, _ = run
        lines = lines_of(finished)
        holds = all(proved(board, place, move, score) for _, place, move, score in lines if score.startswith("mate"))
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
        found += f", {sum(line[3].startswith('mate') for line in lines)} mates proved" if holds else ", a mate unproved"
        by, calls = "fisher/tests/transcripts.rs", 1
        if words[1] == "nodes":
            by, calls = by + ", deepening/src/tests/search_mode.rs", 2
        yield rooted("mate-commands.tsv, default", case["id"], case["command"], requested, run, expected, found,
                     stands and holds, by, calls)
    yield from sessions_from_a_root()
    forced = "6bk/5p1p/5P1P/8/8/p1p5/P7/K7 b - - 0 1"
    run = searched(forced)
    yield rooted("one legal move, then stalemate", "c3c2", "depth 255", 1, run, "one node a depth", f"{run[1].nodes} nodes",
                 run[1].nodes == 255 and len(run[2]) == 255, "deepening/src/tests.rs, and movetime.rs and clocks.rs to depth 5", 3)
    kings_and_pawns = "4k3/p1pppppp/8/8/8/8/P1PPPPPP/4K3 w - - 0 1"
    sizes = [(mib, searched(kings_and_pawns, 10, entries=4 * (mib * 2**20 // (4 * 24)))) for mib in (16, 1)]
    for mib, run in sizes:
        yield rooted("kings and pawns at two sizes of Hash", f"Hash {mib}", "go depth 10", 1, run,
                     "the sizes differ in nodes", f"{run[1].nodes} nodes by this model, not pinned",
                     len({each[1].nodes for _, each in sizes}) == 2 and len(run[2]) == 10, "uci/tests/session.rs")


def sessions_from_a_root():
    """The two sessions above seven pieces whose `go` has to reach depth 5.

    go searchmoves e2e4 depth 5 is the first of its process, so a fresh search is
    the shipped one. go mate 1 depth 5 comes ninth. Six of the eight before it
    end by depth or nodes. The other two end by time, so what they leave in the
    table is not known, and no single search is the shipped one. It is asked
    fresh, and after the eight with the timed two finishing nothing or depth 5.
    """
    def told(source, command, run, kind):
        depth, _, move, score = lines_of(run[2])[-1]
        return rooted(source, "startpos", command, 1, run, "depth 5, no mate", f"depth {depth}, {move} {score}",
                      depth == 5 and score.startswith("cp"), "fisher/tests/transcripts.rs", kind=kind)

    yield told("searchmoves-first.uci, default", "go searchmoves e2e4 depth 5",
               searched(START, 5, eligible=("e2e4",)), "shipped")
    command = "go mate 1 depth 5"
    yield told("go-parameters.uci, default", command, searched(START, 5, mate=1), "control, a fresh table")
    for timed in (0, 5):
        table = model.Table(HASH_16)
        for last, nodes in ((1, None), (255, 20), (timed, None), (timed, None), *[(4, None)] * 4):
            searched(START, last, nodes=nodes, table=table)
        yield told("go-parameters.uci, default", command, searched(START, 5, mate=1, table=table),
                   f"control, after eight searches, the timed two to depth {timed}")


OTHER_COLUMNS = "tests what-is-searched largest-pieces deepest cannot-reduce-because".split()


def others():
    """Every other selective search of the shipped tests, by reading them. The
    counts from staged files are worked out here."""
    def most(path, *columns):
        return max(sum(letter.isalpha() for letter in case[column].removeprefix("fen ").split()[0])
                   for case in rows(EXPECTATIONS / path) for column in columns if case.get(column, "-") != "-")

    wider = next(case for case in rows(EXPECTATIONS / "iteration-18/cutoff.tsv") if case["id"] == "wider-window")
    shallow, few = "a root needs depth 5", "seven pieces or fewer"
    endgames = max(most("iteration-18/endgames.tsv", "fen", "reached"), most("null-move/endgames.tsv", "fen"))
    for row in (
            ("search/src/tests/search_mode.rs", "wider-window, two calls", chess.popcount(chess.Board(wider["fen"]).occupied),
             "depth 2", shallow),
            ("search/src/tests/search_mode.rs", "the start position, two calls, one interrupted", 32, "depth 3", shallow),
            ("search/src/tests/move_order_memory/reuse.rs", "roots asked in both modes", 5, "depth 6", few),
            ("search/src/tests/null_move_trial.rs", "both sets of endgames", endgames, "depth 5", few),
            ("search/src/tests/null_move_trial.rs", "real probes at ply 1", 5, "R 3", few),
            ("search/src/tests/syzygy/ranked_reports.rs", "fisher-fbtr roots", most("fisher-fbtr/sessions.tsv", "position"), "any",
             few),
            ("fisher/tests/transcripts.rs", "fisher-fbtr and fisher-wrmg sessions, iteration-18 endgames", endgames, "any", few),
            ("deepening/src/tests/search_mode.rs, tests/game.rs", "after 1. e4 e5 2. Nf3", 32, "depth 3", shallow),
            ("deepening/tests/search.rs", "roots whose moves tie", 32, "depth 2", shallow),
            ("deepening/src/tests.rs, clocks.rs, movetime.rs, pondering.rs", "the start position, a puzzle and a fork", 32,
             "depth 4", shallow),
            ("deepening, the other roots", "one legal move, mates, tables", 7, "any", few),
            ("uci/tests/threaded_session.rs", "after 1. e4", 32, "depth 4", shallow),
            ("uci/tests/threaded_session.rs", "the puzzle, stopped before its first play", 32, "none", "nothing is played"),
            ("uci/tests and uci/src/session/tests, the other roots", "one legal move, tables", 7, "any", few)):
        found = dict(zip(OTHER_COLUMNS, map(str, row)))
        if (found["cannot-reduce-because"] == few) != (int(found["largest-pieces"]) <= 7):
            raise ValueError(f"{found}")
        yield found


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


SESSION_COLUMNS = "path class pieces side-to-move command moves limit reaches-depth-5 checked-by".split()


def limited_by(line, board):
    """What ends one `go`, as deepening's limits decide it: (depth limit or None,
    milliseconds or None, plays or None, may a depth 5 begin). A clock counts for
    the side to move alone. Without it, a mate limit, `infinite`, `movetime` or
    `nodes`, the depth limit is 4."""
    def number(name):
        found = re.search(rf"\b{name} (-?\d+)", line)
        return int(found[1]) if found else None

    side = "w" if board.turn else "b"
    clock, depth, nodes = number(side + "time"), number("depth"), number("nodes")
    mate = (number("mate") or 0) > 0
    if depth is None and not (clock is not None or mate or re.search(r"\binfinite\b", line)
                              or number("movetime") is not None or nodes is not None):
        depth = 4
    times = [number("movetime")] if number("movetime") is not None else []
    if clock is not None:
        clock = max(clock, 0)
        times.append(min(clock, clock // (number("movestogo") or 30) + (number(side + "inc") or 0)))
    spent = max(min(times) - 10, 0) if times else None
    listed = re.search(r"\bsearchmoves((?: [a-h][1-8][a-h][1-8][qrbn]?)+)", line)
    roots = len(listed[1].split()) if listed else board.legal_moves.count()
    # Each of the four depths before depth 5 plays every root move at least once.
    if (depth is not None and depth < 5) or spent == 0 or (nodes is not None and nodes <= 4 * roots):
        return depth, spent, nodes, "no"
    return depth, spent, nodes, "yes" if depth and spent is None and nodes is None else "perhaps"


def sessions():
    """Every `go` above seven pieces in a shipped session that no depth limit
    below five ends, as the default mode plays it."""
    counted = Counter()
    found = []
    for case in rows(EXPECTATIONS / "selective-search/sessions.tsv"):
        if case["class"] == "historical":
            continue
        board, moves = chess.Board(), ()
        path = HERE.parents[2] / case["path"]
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.startswith("> position"):
                parts = re.fullmatch(r"> position\s+(?:fen\s+(.*?)|startpos)(?:\s+moves\s+(.*))?\s*", line)
                try:
                    asked = tuple((parts[2] or "").lower().split())
                    board, moves = model.game(parts[1] or START, asked)[0], asked
                except (TypeError, ValueError):
                    pass  # A rejected command leaves the position before it.
            if not re.match(r"> go\b", line):
                continue
            counted["go"] += 1
            pieces = chess.popcount(board.occupied)
            if pieces <= 7:
                counted["seven or fewer"] += 1
                continue
            depth, spent, nodes, reaches = limited_by(line, board)
            if depth is not None and depth < 5:
                counted["depth 4 or less"] += 1
                continue
            limit = ", ".join(text for text, applies in (
                (f"depth {depth}", depth), (f"nodes {nodes}", nodes is not None),
                (f"{spent} ms", spent is not None)) if applies) or "stop"
            counted[reaches] += 1
            checked = "structural_sessions" if case["class"] == "exact" else "its literal replies, no searched depth"
            found.append(dict(zip(SESSION_COLUMNS, map(str, (
                case["path"].removeprefix("verification/expectations/"), case["class"], pieces, "white" if board.turn else "black",
                line[2:],
                len(moves), limit, reaches, checked)))))
    return found, counted


COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by audit.py on python-chess 1.11.2, never from fisher.
README.md names the sources and says what each column means. Audited at caa096f4."""
TOTALS = ("source kind cases distinct-questions calls above-seven-pieces with-an-eligible-move with-draws-only "
          "with-a-shorter-attempt eligible-moves ended-by-a-draw shorter-attempts full-attempts answers-that-change").split()


def counted_up(source, kind, cases, distinct, calls, big, chosen):
    """One row. A search with an eligible move need not make an attempt."""
    def add(column):
        return sum(int(row[column]) for row in chosen)

    eligible = [row for row in chosen if int(row["eligible"])]
    return dict(zip(TOTALS, map(str, (
        source, kind, cases, distinct, calls, big, len(eligible), sum(row["shorter"] == "0" for row in eligible),
        sum(row["shorter"] != "0" for row in eligible), add("eligible"), add("drawn"), add("shorter"), add("retried"),
        sum(row["stands"] != "yes" for row in chosen)))))


def totals(direct, searches, reads, counted):
    """Shipped cases, the questions they make and the calls that ask them are
    counted apart, and no control is counted with a shipped call."""
    found = []
    shipped = [row for row in searches if row["kind"] == "shipped"]
    controls = [row for row in searches if row["kind"] != "shipped"]
    for table, question in ((direct, lambda row: row["question"]),
                            (shipped, lambda row: (row["id"], row["command"], row["requested"]))):
        every = []
        for source in dict.fromkeys(row["source"] for row in table):
            chosen = [row for row in table if row["source"] == source]
            cases = {row["id"].split(" limit ")[0].split(" killer ")[0].split(" previous ")[0] for row in chosen}
            every.append(counted_up(source, "shipped", len(cases), len({question(row) for row in chosen}),
                                    sum(int(row.get("calls", 1)) for row in chosen),
                                    sum(int(row["pieces"]) > 7 for row in chosen), chosen))
        both = counted_up("all direct questions" if table is direct else "all searches from a root", "shipped", "-",
                          len({question(row) for row in table}) if table is direct else sum(
                              int(row["distinct-questions"]) for row in every),
                          sum(int(row.get("calls", 1)) for row in table),
                          sum(int(row["pieces"]) > 7 for row in table), table)
        found += every + [both]
    found.append(counted_up("go-parameters.uci, go mate 1 depth 5", "control", 1, len(controls), "-", len(controls), controls))
    asked = sum(int(row["first-reply-searches"]) for row in reads)
    found.append(counted_up("fisher-wrmg/histories.tsv, one mode", "shipped", len(reads), "-", asked, sum(
        int(row["pieces"]) > 7 for row in reads), []))
    sessions = dict.fromkeys(TOTALS, "-") | {
        "source": "every live session, its go commands", "kind": "shipped", "calls": str(counted["go"]),
        "above-seven-pieces": str(counted["go"] - counted["seven or fewer"]),
        "with-an-eligible-move": f"depth 5 certain in {counted['yes']}, possible in {counted['perhaps']}"}
    return found + [sessions]


if __name__ == "__main__":
    check = "--check" in sys.argv
    direct, searches, reads = list(questions()), list(roots()), list(remembered())
    commands, counted = sessions()
    if any(row["stands"] != "yes" for row in direct + searches):
        sys.exit("an answer changes: stop and record it on fisher-d4k.3.1")
    write(HERE, "audit.tsv", COLUMNS, direct, COMMENT, check)
    write(HERE, "audit-roots.tsv", ROOT_COLUMNS, searches, COMMENT, check)
    write(HERE, "audit-others.tsv", OTHER_COLUMNS, list(others()), COMMENT, check)
    write(HERE, "audit-reads.tsv", READ_COLUMNS, reads, COMMENT, check)
    write(HERE, "audit-sessions.tsv", SESSION_COLUMNS, commands, COMMENT, check)
    write(HERE, "audit-totals.tsv", TOTALS, totals(direct, searches, reads, counted), COMMENT, check)
