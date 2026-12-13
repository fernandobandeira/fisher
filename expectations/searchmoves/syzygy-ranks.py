"""The tablebase ranks behind syzygy-fallback.uci, syzygy-ranking.uci and
syzygy-partial-coverage.uci.

Written on 2026-12-13 for fisher-7vo by an author who implements none of it,
on python-chess 1.11.2, without reading fisher's search. Nothing here comes
from fisher.

It derives every record the sessions expect and compares it with the
session, so that each expected move, score, variation and node total has a
source outside fisher:

- Which root moves are eligible: the owner's decision on fisher-7vo
  (2026-11-28). The words after searchmoves up to the first that is not a
  UCI move; each kept if it is a legal move of the root; a duplicate once;
  every legal move when none is kept.
- The tablebase rank of each root move: Stockfish 19's root_probe as its
  search calls it (sf_19, edb0d9db6731067ec50ce619ff372b463bc4dd5d,
  src/syzygy/tbprobe.cpp lines 1790 to 1863), from
  ../syzygy/search/search.py (rank_root_moves), which asks python-chess and
  the shakmaty-syzygy probe every position and stops if they disagree (the
  two witnesses of fisher-r6y D131).
- The score fisher reports for a root move at a root in the tablebase
  (D154): cp 20000 at a rank of at least MAX_DTZ / 2 - 100, cp 1 at any
  other rank above 0, cp 0 at rank 0, and the mirror below it (root_probe's
  bound, line 1805, with Syzygy50MoveRule true), as
  ../syzygy/options/options.py has it.
- Before depth 1 finishes (go nodes 0): the eligible root move of the best
  rank among the eligible root moves. The script refuses a list where two
  eligible root moves share that rank, since the first of them in the order
  of the legal moves has no source outside fisher (D73).
- At a finished depth: the eligible root moves by rank, best first, and
  inside a rank by the score below the move, from
  ../syzygy/search/reference.py with --past-the-horizon and
  --evaluation=tables (plain minimax; below these roots it probes nothing,
  D137). The first min(MultiPV, eligible root moves) are reported. The
  script refuses a tie inside a rank among them, and a mate score.
- The principal variation is literal where the reference gives exactly one
  and it has no move beyond the depth (D154 reports none); else {pv}. At
  a root ranked through the list (below) it is the root move alone at
  depth 1: D154 allows no second move there.
- A depth-1 total is literal at a MultiPV setting of 1 when nothing is
  played past the horizon after any eligible root move of the best rank
  among them (D145: no check, no capture, no promotion to a queen, and a
  legal move): one node per such root move (fisher-wkh.6: only the moves of
  the best rank are searched). Every other total reads {nodes}.

It also checks, for every go whose list leaves out the root move of the
best rank, that this move ranks strictly above every eligible root move:
a search that ignores the list then fails the record.

A root ranked through the list (syzygy-partial-coverage.uci). Stockfish 19
builds its root moves from the list before it ranks them (src/thread.cpp
lines 311 to 323), so root_probe asks the tables about the eligible root
moves only. Where a root move has no table, the root is in the tablebase
for a list of root moves that all have one, and for no other. For such a
root the script:

- asks both witnesses every root move and stops unless they agree, on
  which have no table too. search.py's rank_root_moves stops at a root
  move with no table, so root_probe is written again here for one root
  move; at a root where every root move has a table the script compares
  the two and stops if a row differs.
- checks that with every legal root move the root is not ranked
  (reference.py's probes_inside, the rule of tbprobe.cpp lines 1929 to
  1943), and refuses a go whose eligible root moves do not all have a
  table.
- derives depth 1 only, where nothing below the root is probed whichever
  way the root is taken (D137; a position below the root is at the horizon
  or past it), and checks that the reference probed nothing.
- writes tbhits as a number: one hit for each eligible root move
  (fisher-wkh.6; Stockfish 19, src/search.cpp line 2282). The two earlier
  sessions keep {tbhits}, as staged.
- records what a search that ranks or probes every legal root move would
  send instead (the reference's score and variation for the eligible root
  move, and tbhits 0, since such a search does not rank the root), and
  stops unless the session's record differs from it in the score.

Usage, from this directory:

    python3 -I syzygy-ranks.py PROBE

PROBE is the shakmaty-syzygy probe of ../syzygy/shakmaty-probe. It writes
syzygy-reference.txt, and writes nothing when a check fails or a record of
a session differs. It reads each session beside itself, or in
../uci/searchmoves/ once fisher-7vo has moved it there. The tables are
those the session's SyzygyPath names, under the repository root.

The eligible root moves are printed in python-chess's order of the legal
moves, which decides nothing here.
"""

from pathlib import Path
import re
import subprocess
import sys

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE.parent / "syzygy" / "search"))
import reference  # noqa: E402
import search  # noqa: E402

TABLES = "test-data/syzygy"
# The day the tables were probed and the staged values taken. It is written
# into syzygy-reference.txt (expectations/README.md asks every file for the
# date of its values); change it only when the values are taken again.
TAKEN = "2026-12-13"
# What each SyzygyPath value of the sessions loads: its directories under the
# repository root, and the line fisher sends for them. The second line is
# that of ../uci/syzygy/two-directories.uci (D129), and Stockfish 19's.
PATHS = {
    TABLES: (
        [TABLES],
        "< info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man)."),
    f"{TABLES}:{TABLES}/five pieces": (
        [TABLES, f"{TABLES}/five pieces"],
        "< info string Found 36 WDL and 36 DTZ tablebase files (up to 5-man)."),
}
PATH_OPTION = "> setoption name SyzygyPath value "
SESSIONS = ["syzygy-fallback.uci", "syzygy-ranking.uci", "syzygy-partial-coverage.uci"]
UCI_MOVE = re.compile(r"[a-h][1-8][a-h][1-8][qrbn]?")
INFO = ("< info depth {d} multipv {k} score {s} nodes {n} nps {{nps}} "
        "tbhits {t} time {{time}} pv {pv}")
# root_probe's bound with Syzygy50MoveRule true (tbprobe.cpp line 1805).
BOUND = search.MAX_DTZ // 2 - 100


def session_path(name):
    """Where a session lies: staged beside this script, or active."""
    staged = HERE / name
    return staged if staged.exists() else HERE.parent / "uci" / "searchmoves" / name


def stop(message):
    raise SystemExit(f"{message}; nothing written")


def table_score(rank):
    """D154, in fisher's units, from the rank (root_probe, lines 1850 to 1858)."""
    if rank >= BOUND:
        return 20000
    if rank > 0:
        return 1
    if rank == 0:
        return 0
    return -1 if rank > -BOUND else -20000


def ask(witnesses, boards):
    """(WDL, DTZ) of each board, or None where no table holds it.

    search.Witnesses.ask stops at such a position, so this asks the two
    witnesses again itself. It stops unless they agree, on the positions
    with no table too, and at a WDL with no DTZ, which nothing here uses."""
    fens = [board.fen() for board in boards]
    out = subprocess.run(
        [witnesses.probe, *witnesses.directories],
        input="\n".join(fens) + "\n", capture_output=True, text=True, check=True,
    ).stdout
    theirs = {}
    for line in out.splitlines():
        fen, wdl, dtz = line.split("\t")
        failed = [value.startswith("error") for value in (wdl, dtz)]
        if failed[0] != failed[1]:
            stop(f"shakmaty-syzygy has one of WDL and DTZ alone for {fen}")
        theirs[fen] = None if failed[0] else (int(wdl), int(dtz))
    answers = []
    for board, fen in zip(boards, fens):
        ours = []
        for probe in (witnesses.tablebase.probe_wdl, witnesses.tablebase.probe_dtz):
            try:
                ours.append(probe(board))
            except chess.syzygy.MissingTableError:
                ours.append(None)
        if (ours[0] is None) != (ours[1] is None):
            stop(f"python-chess has one of WDL and DTZ alone for {fen}")
        ours = None if ours[0] is None else tuple(ours)
        if ours != theirs[fen]:
            stop(f"the witnesses disagree on {fen}: python-chess {ours}, "
                 f"shakmaty-syzygy {theirs[fen]}")
        answers.append(ours)
    return answers


def root_probe(board, move, after, rank_dtz):
    """One root move as Stockfish 19's root_probe and root_probe_wdl rank it
    (tbprobe.cpp lines 1812 to 1848 and 1884 to 1894), from the WDL and DTZ
    after it, with Syzygy50MoveRule true and no earlier positions: the row
    search.rank_root_moves gives, (move, zeroing, child WDL, child DTZ, dtz,
    DTZ rank, WDL rank)."""
    child_wdl, child_dtz = after
    cnt50 = board.halfmove_clock
    board.push(move)
    child = board.copy(stack=False)
    board.pop()
    zeroing = child.halfmove_clock == 0
    by_rule = child.halfmove_clock >= 100 and not child.is_checkmate()
    if zeroing:
        dtz = search.dtz_before_zeroing(-child_wdl)
    elif by_rule:
        dtz = 0
    else:
        dtz = -child_dtz
        dtz = dtz + 1 if dtz > 0 else dtz - 1 if dtz < 0 else 0
    if child.is_check() and dtz == 2 and not any(child.legal_moves):
        dtz = 1
    top = search.MAX_DTZ
    if dtz > 0:
        rank = top - (dtz if rank_dtz else 0) if dtz + cnt50 <= 99 else top // 2 - (dtz + cnt50)
    elif dtz < 0:
        rank = (-top - (dtz if rank_dtz else 0) if -dtz * 2 + cnt50 < 100
                else -top // 2 + (-dtz + cnt50))
    else:
        rank = 0
    wdl = 0 if by_rule else -child_wdl
    return (move, zeroing, child_wdl, child_dtz, dtz, rank, search.WDL_TO_RANK[wdl])


def table_names(board):
    """The table of a position's pieces, as each witness spells it."""
    name = chess.syzygy.calc_key(board)
    return sorted({name, chess.syzygy.normalize_tablename(name)})


def quiet_after(board, move):
    """D145: nothing is played past the horizon after `move`."""
    board.push(move)
    try:
        replies = list(board.legal_moves)
        return (bool(replies) and not board.is_check()
                and not any(reference.in_capture_group(board, m) for m in replies))
    finally:
        board.pop()


class Root:
    """A root in the tablebase: every root move's rank, and the reference's
    score and variation below each at the depths asked. `missing` holds the
    root moves with no table; where there is one, the root is in the
    tablebase only for a list whose eligible root moves all have a table."""

    def __init__(self, fen, witnesses, tables, directories):
        self.board = chess.Board(fen)
        self.fen = fen
        if self.board.fen() != fen:
            stop(f"{fen} is not written as python-chess writes it")
        self.tables = tables
        # tbprobe.cpp line 1929.
        self.pieces = len(self.board.piece_map())
        if self.pieces > tables.cardinality or self.board.castling_rights:
            stop(f"{fen}: more pieces than the largest table, or a castling right")
        self.legal = list(self.board.legal_moves)
        children = []
        for move in self.legal:
            self.board.push(move)
            children.append(self.board.copy(stack=False))
            self.board.pop()
        self.at_root, = ask(witnesses, [self.board])
        after = ask(witnesses, children)
        self.rank_dtz = search.dtz_is_dtm(self.board)
        self.rows = {move: root_probe(self.board, move, result, self.rank_dtz)
                     for move, result in zip(self.legal, after) if result is not None}
        self.rank = {move: row[5] for move, row in self.rows.items()}
        self.missing = [move for move in self.legal if move not in self.rows]
        self.absent = sorted({name for move, child in zip(self.legal, children)
                              if move in self.missing for name in table_names(child)})
        for name in self.absent:
            if any((directory / f"{name}.rtbw").exists() for directory in directories):
                stop(f"{fen}: {name} is loaded, and a witness does not find it")
        # With every legal root move: ranked by DTZ, nothing probed below
        # (D137), or not ranked at all.
        if reference.probes_inside(self.board, tables) != bool(self.missing):
            stop(f"{fen}: the reference and the witnesses differ on whether the root is ranked")
        if not self.missing:
            rank_dtz, rows = search.rank_root_moves(self.board, witnesses)
            if rank_dtz != self.rank_dtz or {row[0]: row for row in rows} != self.rows:
                stop(f"{fen}: root_probe here and in search.py differ")
        self.scores = {}

    def below(self, depth):
        """{root move: (score, unique variation or None)} at one depth. With
        every root move in the tables the reference probes nothing (D137).
        Otherwise it probes as a search at a root that is not ranked does,
        which is nothing at depth 1."""
        if depth not in self.scores:
            if self.missing and depth != 1:
                stop(f"{self.fen}: a root move has no table, and only depth 1 is derived")
            before = self.tables.probes
            self.scores[depth] = {
                move: (score, unique)
                for score, move, unique in reference.root_scores(self.board, depth, self.tables)
            }
            if self.tables.probes != before:
                stop(f"{self.fen}: the reference probed below the root at depth {depth}")
        return self.scores[depth]

    def eligible(self, words):
        """The owner's decision of 2026-11-28."""
        listed = []
        for word in words:
            if not UCI_MOVE.fullmatch(word):
                break
            listed.append(word)
        kept = [m for m in self.legal if m.uci() in listed]
        return kept or list(self.legal)

    def best(self, moves):
        top = max(self.rank[m] for m in moves)
        return [m for m in moves if self.rank[m] == top]


def expected(root, command, multipv, text):
    """The records after one go, and its account for syzygy-reference.txt."""
    words = command.split()
    listed = words[words.index("searchmoves") + 1:] if "searchmoves" in words else []
    eligible = root.eligible(listed)
    if any(m in root.missing for m in eligible):
        stop(f"{command}: an eligible root move has no table, so the root is not ranked")
    best = root.best(eligible)
    text.append(f"> {command}    (MultiPV {multipv})")
    text.append("    eligible: " + " ".join(f"{m.uci()}({root.rank[m]})" for m in eligible))
    if root.missing:
        # No rank is best among every root move: some have none.
        if len(set(listed)) != len(listed):
            stop(f"{command}: a duplicate, which Stockfish counts twice in tbhits")
        text.append(f"    every eligible root move has a table, so the root is ranked for this "
                    f"list (root_probe asks the eligible root moves alone); the "
                    f"{len(root.missing)} root moves with no table are not eligible")
    else:
        best_overall = root.best(root.legal)
        left_out = [m for m in best_overall if m not in eligible]
        if not left_out:
            text.append("    the root move of the best rank is eligible")
        elif len(best_overall) != 1 or any(root.rank[m] >= root.rank[left_out[0]]
                                           for m in eligible):
            stop(f"{command}: the root move left out does not rank above every eligible root move")
        else:
            text.append(f"    {left_out[0].uci()} ({root.rank[left_out[0]]}), the best rank, is "
                        "not eligible and ranks above every eligible root move")
    limit = dict(zip(words[1::2], words[2::2]))
    if words[1:3] == ["nodes", "0"]:
        if len(best) != 1:
            stop(f"{command}: {len(best)} eligible root moves share the best rank")
        records = [f"< bestmove {best[0].uci()}"]
    elif words[1] == "depth":
        depth = int(limit["depth"])
        count = min(multipv, len(eligible))
        records = []
        for d in range(1, depth + 1):
            below = root.below(d)
            order = sorted(eligible, key=lambda m: (-root.rank[m], -below[m][0]))
            shown = order[:count]
            # A tie inside a rank that reaches a reported place has no order
            # from outside fisher.
            for first, second in zip(order, order[1:count + 1]):
                if (root.rank[first], below[first][0]) == (root.rank[second], below[second][0]):
                    stop(f"{command}: {first.uci()} and {second.uci()} tie at depth {d}")
            for k, move in enumerate(shown, start=1):
                score, unique = below[move]
                if abs(score) > reference.MATE - 1000:
                    stop(f"{command}: {move.uci()} is a mate at depth {d}")
                pv = (" ".join(m.uci() for m in unique)
                      if unique and len(unique) <= d else "{pv}")
                nodes = "{nodes}"
                if d == 1 and multipv == 1 and all(quiet_after(root.board, m) for m in best):
                    nodes = str(len(best))
                hits = "{tbhits}"
                if root.missing:
                    # D154: no move beyond the depth, and depth 1 is all that
                    # is derived here. One hit for each root move ranked.
                    pv = move.uci()
                    hits = str(len(eligible))
                records.append(INFO.format(d=d, k=k, s=f"cp {table_score(root.rank[move])}",
                                           n=nodes, t=hits, pv=pv))
                text.append(f"    depth {d} variation {k}: {move.uci()} rank {root.rank[move]} "
                            f"table score cp {table_score(root.rank[move])}, "
                            f"score below it {reference.uci_score(score)}")
            if root.missing:
                unranked(root, command, eligible, count, below, records[-count:], text)
        last = records[-count]
        records.append("< bestmove " + last.split(" pv ")[1].split()[0])
        if "{pv}" in last:
            stop(f"{command}: the last depth's first variation is not literal")
    else:
        stop(f"{command}: not a search this script derives")
    text.extend("    " + record for record in records)
    text.append("")
    return records


def unranked(root, command, eligible, count, below, records, text):
    """Depth 1 of a search that ranks or probes every legal root move, at a
    root where one has no table: it does not rank the root, so it searches
    the eligible root moves and reports the scores of its search, with no
    hit. The session's records must differ from it in the score."""
    order = sorted(eligible, key=lambda m: -below[m][0])
    for first, second in zip(order, order[1:count + 1]):
        if below[first][0] == below[second][0]:
            stop(f"{command}: {first.uci()} and {second.uci()} tie where the root is not ranked")
    text.append(f"    a search that ranks or probes every legal root move finds no table for "
                f"{len(root.missing)} of them and does not rank the root; it sends")
    for k, (move, record) in enumerate(zip(order, records), start=1):
        score, unique = below[move]
        other = INFO.format(d=1, k=k, s=reference.uci_score(score), n="{nodes}", t=0,
                            pv=" ".join(m.uci() for m in unique) if unique else "{pv}")
        if other.split(" nodes ")[0] == record.split(" nodes ")[0]:
            stop(f"{command}: the record does not fail a search that ranks every legal root move")
        text.append("    " + other)
    text.append(f"    where the session has the table score and tbhits {len(eligible)}. "
                f"{len(root.rank)} of the {len(root.legal)} legal root moves have a table, "
                f"the count of a search that probes them all.")


def account(root, depths, text):
    """Every root move of a root, best rank first, then those with no table."""
    board = root.board
    text.append(f"root {root.fen}")
    at_root = ("no table" if root.at_root is None
               else f"WDL {root.at_root[0]}, DTZ {root.at_root[1]}")
    if root.missing:
        text.append(f"    {at_root} for the color to move; {len(root.legal)} root moves; "
                    f"{root.pieces} pieces, and the largest table loaded has "
                    f"{root.tables.largest}")
        text.append(f"    {len(root.missing)} root moves have no table ({' or '.join(root.absent)}, "
                    f"as the witnesses name it, is in no directory loaded): with every legal "
                    f"root move, root_probe and root_probe_wdl fail and the root is not ranked. "
                    f"With a list whose eligible root moves all have a table it is ranked by "
                    f"DTZ, with the DTZ in the rank (rankDTZ): "
                    f"{'yes' if root.rank_dtz else 'no'}; probing below the root at depth 1: no")
    else:
        text.append(f"    {at_root} for the color to move; "
                    f"{len(root.legal)} root moves; ranked by DTZ, with the DTZ in the rank "
                    f"(rankDTZ): {'yes' if root.rank_dtz else 'no'}; probing below the root: no")
    text.append("    root move: WDL and DTZ after it (for the other color), root_probe's dtz, "
                "tablebase rank, table score (D154), whether nothing is played past the "
                "horizon after it, then the reference's score and variation below it at each depth")
    for move in sorted(root.legal, key=lambda m: (m in root.missing, -root.rank.get(m, 0))):
        scores = "; ".join(
            f"depth {d} {reference.uci_score(root.below(d)[move][0])} pv "
            + (" ".join(m.uci() for m in root.below(d)[move][1]) if root.below(d)[move][1] else "{pv}")
            for d in depths)
        if move in root.missing:
            text.append(f"    {move.uci()}: no table, quiet "
                        f"{'yes' if quiet_after(board, move) else 'no'}; {scores}")
            continue
        _, zeroing, child_wdl, child_dtz, dtz, rank, _ = root.rows[move]
        text.append(
            f"    {move.uci()}: WDL {child_wdl} DTZ {child_dtz}"
            f"{' (resets the halfmove clock)' if zeroing else ''}, dtz {dtz}, rank {rank}, "
            f"cp {table_score(rank)}, quiet {'yes' if quiet_after(board, move) else 'no'}; {scores}")
    text.append("")


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    probe = sys.argv[1]
    reference.PAST_THE_HORIZON = True
    reference.EVALUATION = "tables"
    loaded = {}
    for value, (names, _) in PATHS.items():
        directories = [ROOT / name for name in names]
        loaded[value] = (search.Witnesses(probe, directories), reference.Tables(directories),
                         directories)
    text = [
        "The tablebase ranks behind syzygy-fallback.uci, syzygy-ranking.uci and",
        "syzygy-partial-coverage.uci (fisher-7vo).",
        f"Values taken on {TAKEN} by syzygy-ranks.py on python-chess {chess.__version__}, with the",
        f"shakmaty-syzygy probe of ../syzygy/shakmaty-probe and the tables of {TABLES}, or",
        "those a session names under its heading. The two witnesses agree on every position",
        "asked, on those with no table too. The scores below a root move are those of",
        "../syzygy/search/reference.py --past-the-horizon --evaluation=tables.",
        "A rank is Stockfish 19's root_probe rank (MAX_DTZ is 262144).",
        "",
    ]
    roots = {}
    goes = 0
    for name in SESSIONS:
        lines = session_path(name).read_text().split("\n")
        records = [line for line in lines if line and not line.startswith("#")]
        value = records[0][len(PATH_OPTION):]
        if (not records[0].startswith(PATH_OPTION) or value not in PATHS
                or records[1] != PATHS[value][1]):
            stop(f"{name} does not start by setting SyzygyPath to tables known here")
        if records[-2:] != ["> quit", "! exit"]:
            stop(f"{name} does not end with quit")
        witnesses, tables, directories = loaded[value]
        text.append(f"session {name}")
        if value != TABLES:
            text.append(f"    SyzygyPath {value}: the directories "
                        + " and ".join(f'"{n}"' for n in PATHS[value][0])
                        + f", the largest table of {tables.largest} pieces")
        text.append("")
        root = None
        multipv = 1
        index = 2
        while index < len(records) - 2:
            record = records[index]
            index += 1
            if record.startswith("> setoption name MultiPV value "):
                multipv = int(record.rsplit(" ", 1)[1])
            elif record.startswith("> position fen "):
                fen = record[len("> position fen "):]
                if (value, fen) not in roots:
                    roots[value, fen] = Root(fen, witnesses, tables, directories)
                root = roots[value, fen]
                account(root, (1,) if root.missing else (1, 2), text)
            elif record.startswith("> go "):
                derived = expected(root, record[2:], multipv, text)
                staged = records[index:index + len(derived)]
                if staged != derived or not records[index + len(derived)].startswith(("> ", "! ")):
                    stop(f"{name}: after '{record}' the session has\n  " + "\n  ".join(staged)
                         + "\nand the derivation gives\n  " + "\n  ".join(derived) + "\n")
                index += len(derived)
                goes += 1
            else:
                stop(f"{name}: unexpected record {record}")
    text.append(f"{goes} searches derived; every record of the {len(SESSIONS)} sessions is "
                "the derivation's.")
    (HERE / "syzygy-reference.txt").write_text("\n".join(text) + "\n")
    print(f"wrote syzygy-reference.txt: {len(roots)} roots, {goes} searches")


if __name__ == "__main__":
    main()
