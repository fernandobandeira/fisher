"""The tablebase ranks behind syzygy-fallback.uci and syzygy-ranking.uci.

Written on 2026-12-13 for fisher-7vo by an author who implements none of it,
on python-chess 1.11.2, without reading fisher's search. Nothing here comes
from fisher.

It derives every record the two sessions expect and compares it with the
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
  and it has no move beyond the depth (D154 reports none); else {pv}.
- A depth-1 total is literal at a MultiPV setting of 1 when nothing is
  played past the horizon after any eligible root move of the best rank
  among them (D145: no check, no capture, no promotion to a queen, and a
  legal move): one node per such root move (fisher-wkh.6: only the moves of
  the best rank are searched). Every other total reads {nodes}.

It also checks, for every go whose list leaves out the root move of the
best rank, that this move ranks strictly above every eligible root move:
a search that ignores the list then fails the record.

Usage, from this directory:

    python3 -I syzygy-ranks.py PROBE

PROBE is the shakmaty-syzygy probe of ../syzygy/shakmaty-probe. It writes
syzygy-reference.txt, and writes nothing when a check fails or a record of
a session differs. It reads each session beside itself, or in
../uci/searchmoves/ once fisher-7vo has moved it there.

The eligible root moves are printed in python-chess's order of the legal
moves, which decides nothing here.
"""

from pathlib import Path
import re
import sys

import chess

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
FOUND = "< info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man)."
SESSIONS = ["syzygy-fallback.uci", "syzygy-ranking.uci"]
UCI_MOVE = re.compile(r"[a-h][1-8][a-h][1-8][qrbn]?")
INFO = ("< info depth {d} multipv {k} score cp {s} nodes {n} nps {{nps}} "
        "tbhits {{tbhits}} time {{time}} pv {pv}")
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
    score and variation below each at the depths asked."""

    def __init__(self, fen, witnesses, tables):
        self.board = chess.Board(fen)
        self.fen = fen
        if self.board.fen() != fen:
            stop(f"{fen} is not written as python-chess writes it")
        self.tables = tables
        if reference.probes_inside(self.board, tables):
            stop(f"{fen}: the reference probes below this root")
        (self.wdl, self.dtz), = witnesses.ask([self.board])
        self.rank_dtz, rows = search.rank_root_moves(self.board, witnesses)
        self.rows = {row[0]: row for row in rows}
        self.rank = {row[0]: row[5] for row in rows}
        self.legal = list(self.board.legal_moves)
        self.scores = {}

    def below(self, depth):
        """{root move: (score, unique variation or None)} at one depth."""
        if depth not in self.scores:
            self.scores[depth] = {
                move: (score, unique)
                for score, move, unique in reference.root_scores(self.board, depth, self.tables)
            }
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
    best_overall = root.best(root.legal)
    best = root.best(eligible)
    left_out = [m for m in best_overall if m not in eligible]
    text.append(f"> {command}    (MultiPV {multipv})")
    text.append("    eligible: " + " ".join(f"{m.uci()}({root.rank[m]})" for m in eligible))
    if left_out:
        if len(best_overall) != 1 or any(root.rank[m] >= root.rank[left_out[0]] for m in eligible):
            stop(f"{command}: the root move left out does not rank above every eligible root move")
        text.append(f"    {left_out[0].uci()} ({root.rank[left_out[0]]}), the best rank, is not "
                    "eligible and ranks above every eligible root move")
    else:
        text.append("    the root move of the best rank is eligible")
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
                records.append(INFO.format(d=d, k=k, s=table_score(root.rank[move]),
                                           n=nodes, pv=pv))
                text.append(f"    depth {d} variation {k}: {move.uci()} rank {root.rank[move]} "
                            f"table score cp {table_score(root.rank[move])}, "
                            f"score below it {reference.uci_score(score)}")
        last = records[-count]
        records.append("< bestmove " + last.split(" pv ")[1].split()[0])
        if "{pv}" in last:
            stop(f"{command}: the last depth's first variation is not literal")
    else:
        stop(f"{command}: not a search this script derives")
    text.extend("    " + record for record in records)
    text.append("")
    return records


def account(root, depths, text):
    """Every root move of a root, best rank first."""
    board = root.board
    text.append(f"root {root.fen}")
    text.append(f"    WDL {root.wdl}, DTZ {root.dtz} for the color to move; "
                f"{len(root.legal)} root moves; ranked by DTZ, with the DTZ in the rank "
                f"(rankDTZ): {'yes' if root.rank_dtz else 'no'}; probing below the root: no")
    text.append("    root move: WDL and DTZ after it (for the other color), root_probe's dtz, "
                "tablebase rank, table score (D154), whether nothing is played past the "
                "horizon after it, then the reference's score and variation below it at each depth")
    for move in sorted(root.legal, key=lambda m: -root.rank[m]):
        _, zeroing, child_wdl, child_dtz, dtz, rank, _ = root.rows[move]
        scores = "; ".join(
            f"depth {d} {reference.uci_score(root.below(d)[move][0])} pv "
            + (" ".join(m.uci() for m in root.below(d)[move][1]) if root.below(d)[move][1] else "{pv}")
            for d in depths)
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
    directory = ROOT / TABLES
    witnesses = search.Witnesses(probe, [directory])
    tables = reference.Tables([directory])
    text = [
        "The tablebase ranks behind syzygy-fallback.uci and syzygy-ranking.uci (fisher-7vo).",
        f"Values taken on {TAKEN} by syzygy-ranks.py on python-chess {chess.__version__}, with the",
        f"shakmaty-syzygy probe of ../syzygy/shakmaty-probe and the tables of {TABLES}. The",
        "two witnesses agree on every position asked. The scores below a root move are those of",
        "../syzygy/search/reference.py --past-the-horizon --evaluation=tables.",
        "A rank is Stockfish 19's root_probe rank (MAX_DTZ is 262144).",
        "",
    ]
    roots = {}
    goes = 0
    for name in SESSIONS:
        lines = session_path(name).read_text().split("\n")
        records = [line for line in lines if line and not line.startswith("#")]
        if records[:2] != [f"> setoption name SyzygyPath value {TABLES}", FOUND]:
            stop(f"{name} does not start by setting SyzygyPath to {TABLES}")
        if records[-2:] != ["> quit", "! exit"]:
            stop(f"{name} does not end with quit")
        text.append(f"session {name}")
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
                if fen not in roots:
                    roots[fen] = Root(fen, witnesses, tables)
                root = roots[fen]
                account(root, (1, 2), text)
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
    text.append(f"{goes} searches derived; every record of both sessions is the derivation's.")
    (HERE / "syzygy-reference.txt").write_text("\n".join(text) + "\n")
    print(f"wrote syzygy-reference.txt: {len(roots)} roots, {goes} searches")


if __name__ == "__main__":
    main()
