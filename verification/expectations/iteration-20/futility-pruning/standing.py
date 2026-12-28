"""What every other shipped question and every mate session gives with futility
pruning. Writes mates.tsv, standing.tsv and old-limits.tsv.

    python3 standing.py [--check]

The functions of ../../iteration-19/audit.py and mates.py run on the search of
futility.py. Each mate that search reports is proved against all defences at
every place, or the file stops. audit.py
asks every selective question the shipped tests ask and says whether its staged
answer still stands. The 20 node limits of iteration 19's delivery.tsv are asked
once more as they were, with no limit on the depth. The file also stops where a
session that sessions.tsv says reduces no longer does, or where delivery.py finds
another row of actual-roots.tsv.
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


def shipped(part):
    """audit.py's own questions, read from the tables with successors.tsv laid over."""
    futility.model.Search = Counted
    whole, audit.rows = audit.rows, lambda path: futility.laid_over(str(path.relative_to(RETAINED.parent)), rows) \
        if path.is_relative_to(RETAINED.parent) else rows(path)
    # Its killer moves need a later reply to a null move, which these ten no longer have: forms.tsv replaces them.
    audit.ordered = lambda case: ()
    Counted.unplayed, found = 0, []
    try:
        for row in getattr(audit, part)():
            found.append((row["source"], row.get("kind", "shipped"), row["stands"], row["id"], Counted.unplayed))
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
    for source, kind, _, _, count in asked:
        unplayed[source, kind] += count
    write(HERE, "old-limits.tsv", OLD, limited, COMMENT, check)
    write(HERE, "mates.tsv", MATES, proved, COMMENT, check)
    write(HERE, "standing.tsv", STANDING, [dict(zip(STANDING, (*name, str(count), "all", str(unplayed[name]))))
                                           for name, count in counted.items()], COMMENT, check)
