"""What every other shipped question and every mate session gives with futility
pruning. Writes mates.tsv, standing.tsv and old-limits.tsv.

    python3 standing.py [--check]

The functions of ../../iteration-19/audit.py and mates.py run on the search of
futility.py. Each mate that search reports is proved against all defences at
every place, or the file stops. audit.py asks the selective questions of the
shipped tests and compares what it has a staged value for: the side of beta,
what the null move does, a length, a count, a depth or a report. README.md says
which for each source. Ten direct questions that finish have no staged null move
there, and four of those no staged answer either. So against() compares more,
with what the shipped tests assert of them: how a draw is returned, the score of
a cutoff and the score behind a refused mate. The 20 node limits of iteration
19's delivery.tsv are asked once more as they were, with no limit on the depth.
The file also stops where a session that sessions.tsv says reduces no longer
does, or where delivery.py finds another row of actual-roots.tsv, or where a
session that ends early does not report the mate that sessions.tsv lets it stop
on.
"""

from collections import Counter
from concurrent.futures import ProcessPoolExecutor
import sys

import futility
from futility import HERE, RETAINED
import audit
import delivery
import mates
from tables import rows, write

JOBS = 8  # Processes at once.
COMMENT = """\
Derived for fisher-d4k.4.1 on 2026-12-28 by standing.py on python-chess 1.11.2, never from fisher.
README.md says what each column means. ../../iteration-19/proof.py proves every mate against all defences."""
MATES = "name root multipv go must-finish may-stop-on last-depth last-depth-in-iteration-19 mates-proved unplayed".split()
OLD = ("name go nodes last-finished-depth last-finished-depth-in-iteration-19 last-reported-nodes "
       "last-reported-nodes-in-iteration-19").split()
STANDING = "source kind questions stand unplayed".split()


class Counted(futility.Search):
    """Counts the moves left unplayed and those searched shorter, whoever watches."""

    unplayed = reductions = 0

    def tell(self, kind, **facts):
        Counted.unplayed += kind == "omitted"
        Counted.reductions += kind == "move" and bool(facts["reduced"])
        super().tell(kind, **facts)


def session(row):
    """One selective session, asked and judged as mates.py does it. The exact
    search leaves nothing unplayed, so its sessions stand as they are."""
    futility.model.Search = Counted
    found = [each for each in rows(RETAINED / "root-mates.tsv") if each["root"] == row["root"]]
    words, Counted.unplayed, Counted.reductions = row["go"].split(), 0, 0
    limits = dict(zip(words[1::2], map(int, words[2::2])))
    _, _, finished, _ = audit.searched(row["fen"], limits["depth"], int(row["multipv"]), limits.get("mate"))
    reports = [report for report in audit.lines_of(finished) if report[3].startswith("mate")]
    for _, place, move, score in reports:
        if mates.judged(found, row["root"], place, move, score)[0] != "true":
            raise ValueError(f"{row['name']}: {move} {score} at place {place} is not proved")
    last = finished[-1].depth
    if row["must-finish"] != "-" and str(last) != row["must-finish"]:
        raise ValueError(f"{row['name']}: stops at depth {last}")
    if last < limits["depth"] and [score for depth, place, _, score in reports if (depth, place) == (last, 1)] != [row["may-stop-on"]]:
        raise ValueError(f"{row['name']}: stops at depth {last} without {row['may-stop-on']}")
    if row["reductions-by-the-model"] != "0" and not Counted.reductions:
        raise ValueError(f"{row['name']}: nothing is searched shorter")
    return dict(zip(MATES, map(str, (
        row["name"], row["root"], row["multipv"], row["go"], row["must-finish"], row["may-stop-on"], last,
        row["last-depth-by-the-model"], len(reports), Counted.unplayed))))


def old_limit(row):
    """One row of delivery.tsv at the limit iteration 19 gave it."""
    futility.model.Search = Counted
    limit = int(row["nodes"])
    go = futility.model.Go(futility.chess.Board(row["fen"]), table=futility.model.Table(delivery.HASH_16), allowance=limit)
    finished = go.run(futility.model.SPAN)  # Deeper than any of them gets.
    if go.nodes != limit or row["go"] != f"go nodes {limit}":
        raise ValueError(f"{row['name']}: ends after {go.nodes} nodes")
    return dict(zip(OLD, (row["name"], row["go"], str(go.nodes), str(finished[-1].depth), row["last-finished-depth"],
                          str(sum(depth.nodes for depth in finished)), row["last-reported-nodes"])))


def actual_root(row):
    """One row of actual-roots.tsv, in both modes, by the function that wrote the table."""
    futility.model.Search = Counted
    delivery.roots = lambda: [(row["root"], "", row["fen"])]  # actual() asks it for the first of its places.
    return next(delivery.actual()) == row


def against(source, case, found, nulls):
    """(what is compared, whether it holds) for one answer, beyond what audit.py
    compares. The values are those of the retained tables and of the assertions of
    crates/search/src/tests/null_move_trial.rs. `nulls` are the null moves at the question."""
    value, beta = found.value, case.get("beta", "-")
    if case.get("forbidden-by") == "draw-by-rule":
        # check_second_occurrence, repetitions_wholly_below_a_trial_still_draw and check_cutoff_score.
        origin = futility.model.SECOND if "second occurrence" in source else futility.model.DRAW
        return "draw", (value.score, value.origin, found.nodes, nulls) == (0, origin, 0, [])
    if source == "mate-behind-a-null-move.tsv":
        # permitted_trial_return: one of the replies that reach beta. A mate among them is refused.
        permitted = {audit.bound(row["score"], 1) for row in rows(RETAINED.parent / "iteration-18" / source)
                     if row["id"] == case["id"] and row["reaches-beta"] == "yes"}
        score = nulls[0]["score"] if len(nulls) == 1 else None
        cuts = score in permitted and score <= futility.model.ORDINARY
        return "mate", score in permitted and (value.score == audit.bound(beta, 1) if cuts else value.score < audit.bound(beta, 1))
    if case.get("cutoff-score", "-") != "-":
        return "cutoff", value.score == int(case["cutoff-score"])
    if case.get("finishes") == "yes":
        return "cutoff", value.score == int(beta)  # check_node_answer.
    return None, True


def direct(kept=lambda row: True):
    """audit.py's direct questions of the rows kept: each row it writes, with what against() compares."""
    ask, audited, asked = audit.ask, audit.audited, []

    def watched(*question):
        nulls = []
        found = ask(*question, watch=lambda kind, facts: nulls.append(facts) if kind == "null" and facts["ply"] == question[2] else None)
        asked.append((found, nulls))
        return found

    def compared(source, case, *staged, **more):
        asked.clear()
        row = audited(source, case, *staged, **more)
        told = {against(source, case, *each) for each in asked}  # With the late move reduction and without.
        if len(told) != 1 or not all(holds for _, holds in told):
            raise ValueError(f"{source} {row['id']}: {told}")
        return row | {"compared": told.pop()[0]}

    whole, audit.rows = audit.rows, lambda path: [row for row in laid_over(path) if kept(row)]
    audit.ask, audit.audited = watched, compared
    try:
        yield from audit.questions()
    finally:
        audit.ask, audit.audited, audit.rows = ask, audited, whole


def laid_over(path):
    """A table that audit.py reads, with successors.tsv laid over."""
    return futility.laid_over(str(path.relative_to(RETAINED.parent)), rows) if path.is_relative_to(RETAINED.parent) else rows(path)


def shipped(part):
    """audit.py's own questions, its searches from a root or its direct ones."""
    futility.model.Search = Counted
    # Its killer moves need a later reply to a null move, which these ten no longer have: forms.tsv replaces them.
    # The third call left out hands on a previous variation, and no script here makes it.
    audit.ordered = lambda case: ()
    whole, audit.rows = audit.rows, laid_over
    Counted.unplayed, found = 0, []
    try:
        for row in audit.roots() if part == "roots" else direct():
            found.append((row["source"], row.get("kind", "shipped"), row["stands"], row["id"], Counted.unplayed, row.get("compared")))
            Counted.unplayed = 0
    finally:
        audit.rows = whole
    return found


if __name__ == "__main__":
    check = "--check" in sys.argv
    with ProcessPoolExecutor(JOBS) as pool:
        parts = [pool.submit(shipped, part) for part in ("roots", "questions")]
        reduce_as_before = pool.map(actual_root, rows(RETAINED / "actual-roots.tsv"))
        limited = list(pool.map(old_limit, rows(RETAINED / "delivery.tsv")))
        proved = list(pool.map(session, rows(RETAINED / "sessions.tsv")))
        asked = [row for part in parts for row in part.result()]
        if not all(reduce_as_before):
            sys.exit("delivery.py finds another row of actual-roots.tsv")
    fallen = [row for row in asked if row[2] != "yes"]
    if fallen:
        sys.exit(f"{len(fallen)} staged answers no longer stand: {fallen}")
    counted, unplayed = Counter(row[:2] for row in asked), Counter()
    for source, kind, _, _, count, _ in asked:
        unplayed[source, kind] += count
    write(HERE, "old-limits.tsv", OLD, limited, COMMENT, check)
    write(HERE, "mates.tsv", MATES, proved, COMMENT, check)
    write(HERE, "standing.tsv", STANDING, [dict(zip(STANDING, (*name, str(count), "all", str(unplayed[name]))))
                                           for name, count in counted.items()], COMMENT, check)
    more = Counter(row[5] for row in asked if row[5])
    print(f"{len(asked)} questions. Beyond audit.py: {more['draw']} draws, {more['cutoff']} scores of a cutoff, {more['mate']} scores that "
          f"hide a mate, and {sum(row['last-depth'] != row['go'].split()[-1] for row in proved)} sessions that end early on the staged mate")
