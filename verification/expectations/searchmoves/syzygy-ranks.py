"""The tablebase ranks behind syzygy-fallback.uci, syzygy-ranking.uci,
syzygy-partial-coverage.uci and syzygy-excluded-broken-table.uci.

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
moves only. Where the witnesses give no result for a root move, the root
is in the tablebase for a list of root moves that all have one, and for no
other. No result is not the same as no table. A witness gives a result
without the table of the pieces after the root move when a capture that
wins decides its probe first (python-chess 1.11.2, chess/syzygy.py,
probe_ab). At the root of syzygy-partial-coverage.uci the pieces after 26
root moves have no table: the witnesses give a result for 5 of them and
none for 21. The script's own names and messages say "no table" of a root
move with no result. For every go the script also requires a loaded WDL
table for the pieces after each eligible root move and after any further
sequence of legal captures. Two kings need no table. A missing WDL table
stops the derivation even when both witnesses give a result. This check
only concerns WDL files. For a root ranked through the list the script:

- asks both witnesses every root move and stops unless they agree, on
  which have no result too. search.py's rank_root_moves stops at a root
  move with no result, so root_probe is written again here for one root
  move; at a root where every root move has a result the script compares
  the two and stops if a row differs.
- checks that with every legal root move the root is not ranked
  (reference.py's probes_inside, the rule of tbprobe.cpp lines 1929 to
  1943), and refuses a go whose eligible root moves do not all have a
  result.
- derives depth 1 only, where nothing below the root is probed whichever
  way the root is taken (D137; a position below the root is at the horizon
  or past it), and checks that the reference probed nothing.
- writes tbhits as a number: one hit for each eligible root move
  (fisher-wkh.6; Stockfish 19, src/search.cpp line 2282). The two earlier
  sessions keep {tbhits}, as staged.
- records what a search that requires a result for every legal root move
  would send instead (the reference's score and variation for the eligible
  root move, and tbhits 0, since such a search does not rank the root),
  and stops unless the session's record differs from it in the score.
  Probing every legal root move is another matter: a search that probes
  them all can send the session's record, when it passes over those with
  no result and both ranks and counts hits for the eligible root moves
  alone. If it counts a hit for every result instead, its tbhits depends
  on its probe. Counting the witnesses' results gives 6. A probe that
  gives no result where the pieces have no table, as D139 of fisher-r6y
  (the table catalog) decides for fisher's, gives a result after a5d8
  alone: counting that gives 1, the session's. This session checks which
  root moves decide whether the root is ranked. The session with the
  broken table, below, checks which root moves are probed.

A broken table (syzygy-excluded-broken-table.uci). The SyzygyPath names
../../fixtures/syzygy/broken/wdl-bad-magic before the intact tables, and
the first table found of a name is the one read (Stockfish 19,
tbprobe.cpp lines 253 to 262). Both witnesses read the table of the
directory added last, so the script hands them the directories in the
reverse order, and checks on the position of ../syzygy/broken.tsv that
each then gives its error for the bad magic number. A root move is broken
where both witnesses give that error for the position after it. Such a
root is treated as one ranked through the list, with these differences:

- the script reads the first four bytes of the table each broken root
  move reads, and stops unless they are not the WDL magic number (the
  structural check of fisher-r6y D135);
- it also ranks every root move with the intact tables alone, for the
  account, and stops unless a root move that is not broken has the same
  row with them;
- the reference is asked with no table at all: at depth 1 it probes none;
- what a search that probes every legal root move does comes from the
  rules, not from a probe: the table is reported, never read as a result
  (D135), and fisher ends with one info string (D130). The script writes
  the text ../syzygy/README.md proposes for it. It also records what a
  search would send if it took the broken table for a missing one, which
  D135 forbids, and also required a table for every legal root move: such
  a search would not rank the root. Without the second assumption the
  record does not follow. A search that dropped the error and still ranked
  and counted hits for the eligible root moves alone would send the
  session's record, and the session cannot see a probe that leaves no
  trace.

Usage, from this directory:

    python3 -I syzygy-ranks.py PROBE

PROBE is the shakmaty-syzygy probe of ../syzygy/shakmaty-probe. It writes
syzygy-reference.txt, and writes nothing when a check fails or a record of
a session differs. It reads each session beside itself, or in
../uci/searchmoves/ once fisher-7vo has moved it there. The tables are
those the session's SyzygyPath names, under the repository root.

The eligible root moves are printed in python-chess's order of the legal
moves, which decides nothing here.

The go commands must match the form staged in syzygy-generator-commands.tsv.
The whole command is checked before deriving a record. A command in the
form still has to pass the checks that follow.

Sessions use LF or CRLF line endings. Before deriving any search, the script
refuses a lone CR or a send outside the plain byte form staged in
syzygy-generator-send-bytes.tsv. Each send must also use a form staged in
syzygy-generator-records.tsv. The script checks the sessions in output
order and each session from the top.
"""

from pathlib import Path
import re
import subprocess
import sys

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE.parent / "syzygy" / "search"))
import reference  # noqa: E402
import search  # noqa: E402

TABLES = "verification/fixtures/syzygy"
# The day the tables were probed and the staged values taken. It is written
# into syzygy-reference.txt (verification/expectations/README.md asks every file for the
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
PATHS[f"{TABLES}/broken/wdl-bad-magic:{TABLES}"] = (
    # KRvKN lies in both directories and is counted once (Stockfish 19,
    # tbprobe.cpp lines 572 to 595, and its own Found line).
    [f"{TABLES}/broken/wdl-bad-magic", TABLES], PATHS[TABLES][1])
PATH_OPTION = "> setoption name SyzygyPath value "
MULTIPV_OPTION = "> setoption name MultiPV value "
FEN_RECORD = "> position fen "
GO_RECORD = "> go "
QUIT_RECORD = "> quit"
SESSIONS = ["syzygy-fallback.uci", "syzygy-ranking.uci", "syzygy-partial-coverage.uci",
            "syzygy-excluded-broken-table.uci"]
# What ask gives where a probe reads a table with a bad magic number.
BROKEN = "broken"
# The first four bytes of a WDL table (tbprobe.cpp line 340).
WDL_MAGIC = bytes([0x71, 0xE8, 0x23, 0x5D])
# The position ../syzygy/broken.tsv probes: both witnesses give an error for
# it when they read the copy of KRvKN.rtbw with a bad magic number.
BROKEN_CONTROL = "8/8/8/1n1R4/8/5K1k/8/8 b - - 0 1"
UCI_MOVE = r"[a-h][1-8][a-h][1-8][qrbn]?"
GO_FORM = re.compile(rf"go (?:depth [1-9][0-9]*|nodes 0)"
                     rf"(?: searchmoves {UCI_MOVE}(?: {UCI_MOVE})*)?")
INFO = ("< info depth {d} multipv {k} score {s} nodes {n} nps {{nps}} "
        "tbhits {t} time {{time}} pv {pv}")
# root_probe's bound with Syzygy50MoveRule true (tbprobe.cpp line 1805).
BOUND = search.MAX_DTZ // 2 - 100


def session_path(name):
    """Where a session lies: staged beside this script, or active."""
    staged = HERE / name
    return staged if staged.exists() else HERE / "sessions" / name


def session_records(name):
    """Read a session and check each send's bytes and form."""
    lines = session_path(name).read_bytes().split(b"\n")
    records = []
    for number, line in enumerate(lines, 1):
        # A CR belongs to the line ending only when followed by LF.
        if number < len(lines) and line.endswith(b"\r"):
            line = line[:-1]
        if b"\r" in line:
            stop(f"{name}:{number}: lone CR in session line")
        if line.startswith(b">") and (not line.startswith(b"> ") or b"\\" in line
                                      or any(not 0x20 <= byte <= 0x7e for byte in line)):
            stop(f"{name}:{number}: unsupported send record {line!r}")
        record = line.decode("utf-8")
        if not record or record.startswith("#"):
            continue
        if record.startswith(GO_RECORD):
            check_go(record[2:])
        elif (record.startswith("> ") and record != QUIT_RECORD
              and not record.startswith((PATH_OPTION, MULTIPV_OPTION, FEN_RECORD))):
            stop(f"{name}:{number}: unsupported send command {record[2:]!r}")
        records.append(record)
    return records


def stop(message):
    raise SystemExit(f"{message}; nothing written")


def check_go(command):
    if GO_FORM.fullmatch(command) is None:
        stop(f"{command!r}: unsupported go syntax")


def table_score(rank):
    """D154, in fisher's units, from the rank (root_probe, lines 1850 to 1858)."""
    if rank >= BOUND:
        return 20000
    if rank > 0:
        return 1
    if rank == 0:
        return 0
    return -1 if rank > -BOUND else -20000


def settle(fen, witness, wdl, dtz):
    """One witness's WDL and DTZ as one answer: (WDL, DTZ), None where the
    witness finds no table for its probe, BROKEN where a table read has a
    bad magic number. A witness with a number for one and not the other stops the
    script: nothing here uses it."""
    if BROKEN in (wdl, dtz):
        return BROKEN
    if (wdl is None) != (dtz is None):
        missing, available = ("WDL", "DTZ") if wdl is None else ("DTZ", "WDL")
        stop(f"{witness} gives {available} but no {missing} result for {fen}")
    return None if wdl is None else (wdl, dtz)


def ask(witnesses, boards):
    """(WDL, DTZ) of each board, None where the witnesses have no result
    for it, or BROKEN where its probe reads a table with a bad magic
    number.

    search.Witnesses.ask stops at such positions, so this asks the two
    witnesses again itself. It stops unless they agree, on the positions
    with no result and on the broken ones too."""
    fens = [board.fen() for board in boards]
    out = subprocess.run(
        [witnesses.probe, *witnesses.directories],
        input="\n".join(fens) + "\n", capture_output=True, text=True, check=True,
    ).stdout

    def theirs_value(fen, value):
        if not value.startswith("error"):
            return int(value)
        if "invalid magic header" in value:
            return BROKEN
        if "table not found" in value:
            return None
        stop(f"shakmaty-syzygy on {fen}: {value}")

    theirs = {}
    for line in out.splitlines():
        fen, wdl, dtz = line.split("\t")
        theirs[fen] = settle(fen, "shakmaty-syzygy",
                             theirs_value(fen, wdl), theirs_value(fen, dtz))
    answers = []
    for board, fen in zip(boards, fens):
        ours = []
        for probe in (witnesses.tablebase.probe_wdl, witnesses.tablebase.probe_dtz):
            try:
                ours.append(probe(board))
            except chess.syzygy.MissingTableError:
                ours.append(None)
            except OSError as error:
                if "invalid magic header" not in str(error):
                    raise
                ours.append(BROKEN)
        ours = settle(fen, "python-chess", *ours)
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


def first_table(board, directories):
    """The WDL table of a position's pieces that a SyzygyPath of these
    directories reads, as a path under the repository root: the first found
    (Stockfish 19, tbprobe.cpp lines 253 to 262). None if no directory has it."""
    name = chess.syzygy.normalize_tablename(chess.syzygy.calc_key(board))
    path = first_wdl_file(name, directories)
    return path.relative_to(ROOT).as_posix() if path is not None else None


def first_wdl_file(name, directories):
    for directory in directories:
        path = directory / f"{name}.rtbw"
        if path.is_file():
            return path
    return None


def missing_wdl(board, directories):
    """The capture sequence and material of the first missing WDL table."""
    position = board.copy(stack=False)

    def walk(captures):
        if position.occupied == position.kings:
            return None
        name = chess.syzygy.normalize_tablename(chess.syzygy.calc_key(position))
        if first_wdl_file(name, directories) is None:
            return captures, name
        for move in list(position.generate_legal_captures()):
            position.push(move)
            missing = walk((*captures, move))
            position.pop()
            if missing is not None:
                return missing
        return None

    return walk(())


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
    root moves the witnesses give no result for and `broken` those whose
    probe reads a table with a bad magic number; where there is one of either, the root is in
    the tablebase only for a list whose eligible root moves all have a
    result (`through_list`)."""

    def __init__(self, fen, witnesses, tables, directories, intact):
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
        self.children = dict(zip(self.legal, children))
        self.directories = directories
        self.at_root, = ask(witnesses, [self.board])
        after = ask(witnesses, children)
        self.rank_dtz = search.dtz_is_dtm(self.board)
        self.rows = {move: root_probe(self.board, move, result, self.rank_dtz)
                     for move, result in zip(self.legal, after)
                     if result is not None and result != BROKEN}
        self.rank = {move: row[5] for move, row in self.rows.items()}
        self.missing = [move for move, result in zip(self.legal, after) if result is None]
        self.broken = [move for move, result in zip(self.legal, after) if result == BROKEN]
        self.unasked = self.missing + self.broken
        self.through_list = bool(self.unasked)
        self.reads = {move: first_table(child, directories)
                      for move, child in zip(self.legal, children)}
        self.intact = None
        if self.broken:
            self.check_broken(fen, intact)
        self.absent = sorted({name for move, child in zip(self.legal, children)
                              if move in self.missing for name in table_names(child)})
        for name in self.absent:
            if any((directory / f"{name}.rtbw").exists() for directory in directories):
                stop(f"{fen}: {name} is loaded, and a witness does not find it")
        # With every legal root move: ranked by DTZ, nothing probed below
        # (D137), or not ranked at all. The reference cannot be asked where a
        # table is broken: it stops at the error, as it should.
        if not self.broken and reference.probes_inside(self.board, tables) != bool(self.missing):
            stop(f"{fen}: the reference and the witnesses differ on whether the root is ranked")
        if not self.unasked:
            rank_dtz, rows = search.rank_root_moves(self.board, witnesses)
            if rank_dtz != self.rank_dtz or {row[0]: row for row in rows} != self.rows:
                stop(f"{fen}: root_probe here and in search.py differ")
        self.scores = {}

    def check_broken(self, fen, intact):
        """A root where a root move reads a broken table: the table is the
        first of its name in the SyzygyPath and its magic number is wrong;
        every other root move reads a table whose magic number is right and
        has the row the intact tables alone give it."""
        if self.missing:
            stop(f"{fen}: root moves with no table beside broken ones are not derived")
        for move in self.legal:
            path = self.reads[move]
            if path is None:
                stop(f"{fen}: no table for the position after {move.uci()}")
            bad = (ROOT / path).read_bytes()[:4] != WDL_MAGIC
            if bad != (move in self.broken):
                stop(f"{fen}: {path} and the witnesses differ after {move.uci()}")
        rank_dtz, rows = search.rank_root_moves(self.board, intact)
        self.intact = {row[0]: row for row in rows}
        if rank_dtz != self.rank_dtz:
            stop(f"{fen}: rankDTZ here and in search.py differ")
        for move, row in self.rows.items():
            if row != self.intact[move]:
                stop(f"{fen}: {move.uci()} differs with the intact tables alone")

    def below(self, depth):
        """{root move: (score, unique variation or None)} at one depth. With
        every root move in the tables the reference probes nothing (D137).
        Otherwise it probes as a search at a root that is not ranked does,
        which is nothing at depth 1; where a table is broken it is given no
        table at all."""
        if depth not in self.scores:
            if self.through_list and depth != 1:
                stop(f"{self.fen}: a root move has no table, and only depth 1 is derived")
            before = self.tables.probes
            tables = reference.NO_TABLES if self.broken else self.tables
            self.scores[depth] = {
                move: (score, unique)
                for score, move, unique in reference.root_scores(self.board, depth, tables)
            }
            if self.tables.probes != before:
                stop(f"{self.fen}: the reference probed below the root at depth {depth}")
        return self.scores[depth]

    def eligible(self, words):
        """Apply the owner's decision of 2026-11-28 to the checked list."""
        legal = {move.uci(): move for move in self.legal}
        kept = {}
        for word in words:
            if word in legal:
                kept[word] = legal[word]
        return list(kept.values()) or list(self.legal)

    def best(self, moves):
        top = max(self.rank[m] for m in moves)
        return [m for m in moves if self.rank[m] == top]


def expected(root, command, multipv, text):
    """The records after one go, and its account for syzygy-reference.txt."""
    check_go(command)
    words = command.split(" ")
    listed = words[4:]
    eligible = root.eligible(listed)
    if any(m in root.unasked for m in eligible):
        stop(f"{command}: an eligible root move has no table, so the root is not ranked")
    for move in eligible:
        missing = missing_wdl(root.children[move], root.directories)
        if missing is not None:
            captures, name = missing
            after = " after " + " ".join(capture.uci() for capture in captures) if captures else ""
            stop(f"{command}: eligible root move {move.uci()}{after}: "
                 f"missing WDL table {name}.rtbw")
    eligible = [move for move in root.legal if move in eligible]
    best = root.best(eligible)
    text.append(f"> {command}    (MultiPV {multipv})")
    text.append("    eligible: " + " ".join(f"{m.uci()}({root.rank[m]})" for m in eligible))
    if root.through_list:
        # No rank is best among every root move: some have none.
        if len(set(listed)) != len(listed):
            stop(f"{command}: a duplicate, which Stockfish counts twice in tbhits")
        kind = "that read the broken table" if root.broken else "with no result"
        text.append(f"    every eligible root move has a table, so the root is ranked for this "
                    f"list (root_probe asks the eligible root moves alone); the "
                    f"{len(root.unasked)} root moves {kind} are not eligible")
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
    if words[1] == "nodes":
        if len(best) != 1:
            stop(f"{command}: {len(best)} eligible root moves share the best rank")
        records = [f"< bestmove {best[0].uci()}"]
    else:
        depth = int(words[2])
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
                if root.through_list:
                    # D154: no move beyond the depth, and depth 1 is all that
                    # is derived here. One hit for each root move ranked.
                    pv = move.uci()
                    hits = str(len(eligible))
                records.append(INFO.format(d=d, k=k, s=f"cp {table_score(root.rank[move])}",
                                           n=nodes, t=hits, pv=pv))
                text.append(f"    depth {d} variation {k}: {move.uci()} rank {root.rank[move]} "
                            f"table score cp {table_score(root.rank[move])}, "
                            f"score below it {reference.uci_score(score)}")
            if root.broken:
                ends(root, text)
            if root.through_list:
                unranked(root, command, eligible, count, below, records[-count:], text)
        last = records[-count]
        records.append("< bestmove " + last.split(" pv ")[1].split()[0])
        if "{pv}" in last:
            stop(f"{command}: the last depth's first variation is not literal")
    text.extend("    " + record for record in records)
    text.append("")
    return records


def unranked(root, command, eligible, count, below, records, text):
    """Depth 1 of a search that requires a result for every legal root
    move, at a root where one has none: it does not rank the root, so it
    searches the eligible root moves and reports the scores of its search,
    with no hit. The session's records must differ from it in the score.

    This is not every search that probes every legal root move. One that
    probes them all can send the session's records, when it passes over
    those with no result and both ranks and counts hits for the eligible
    root moves alone. If it counts a hit for every result instead, its
    tbhits depends on its probe. The witnesses give a result for some root
    moves whose pieces have no table, where a capture that wins decides
    the probe. A probe that gives no result where the pieces have no
    table, as D139 of fisher-r6y (the table catalog) decides for fisher's,
    counts fewer. At the root of syzygy-partial-coverage.uci the first
    count is 6 and the second 1, the session's.
    syzygy-partial-coverage.uci checks which root moves decide whether the
    root is ranked, and syzygy-excluded-broken-table.uci which root moves
    are probed.

    At a root with a broken table the same records need two assumptions:
    the search takes the broken table for a missing one, which D135
    forbids, and it requires a table for every legal root move. A search
    that drops the error and still ranks and counts hits for the eligible
    root moves alone sends the session's records: the session cannot see a
    probe that leaves no trace."""
    order = sorted(eligible, key=lambda m: -below[m][0])
    for first, second in zip(order, order[1:count + 1]):
        if below[first][0] == below[second][0]:
            stop(f"{command}: {first.uci()} and {second.uci()} tie where the root is not ranked")
    if root.broken:
        text.append("    a search that took the broken table for a missing one, which D135 "
                    "forbids, and required a table for every legal root move would not "
                    "rank the root; it would send")
    else:
        text.append(f"    a search that requires a result for every legal root move has none "
                    f"for {len(root.missing)} of them from the witnesses' probe, and none for "
                    f"{sum(root.reads[m] is None for m in root.legal)} from a probe that gives "
                    f"no result where the pieces have no table. Either way it does not rank "
                    f"the root; it sends")
    for k, (move, record) in enumerate(zip(order, records), start=1):
        score, unique = below[move]
        other = INFO.format(d=1, k=k, s=reference.uci_score(score), n="{nodes}", t=0,
                            pv=" ".join(m.uci() for m in unique) if unique else "{pv}")
        if other.split(" nodes ")[0] == record.split(" nodes ")[0]:
            stop(f"{command}: the record does not fail a search that does not rank the root")
        text.append("    " + other)
    if root.broken:
        text.append(f"    where the session has the table score and tbhits {len(eligible)}. "
                    f"A search that dropped the error and still ranked and counted hits for "
                    f"the eligible root moves alone would send the session's record: the "
                    f"session cannot see a probe that leaves no trace.")
    else:
        text.append(f"    where the session has the table score and tbhits {len(eligible)}. "
                    f"A search that probes every legal root move can send the session's "
                    f"record, when it passes over those with no result and both ranks and "
                    f"counts hits for the eligible root moves alone. If it counts a hit for "
                    f"every result instead, its tbhits depends on its probe. The witnesses "
                    f"give a result for {len(root.rank)} of the {len(root.legal)} legal root "
                    f"moves, {sum(root.reads[m] is None for m in root.rank)} of them with no "
                    f"table for the pieces after the move: counting every result of theirs "
                    f"gives tbhits {len(root.rank)}. A probe that gives no result where the "
                    f"pieces have no table, as D139 of fisher-r6y (the table catalog) decides "
                    f"for fisher's, has "
                    f"{sum(root.reads[m] is not None for m in root.rank)} of those "
                    f"{len(root.rank)} results: counting every result of its own gives tbhits "
                    f"{sum(root.reads[m] is not None for m in root.rank)}. This session "
                    f"checks which root moves decide whether the root is ranked, and "
                    f"syzygy-excluded-broken-table.uci which root moves are probed.")


def ends(root, text):
    """What a search that probes every legal root move does where one reads
    a broken table, by the rules: D135 (reported, never read as a result)
    and D130 (fisher ends with one info string). The text is the one
    ../syzygy/README.md proposes, "The texts fisher ends with"."""
    tables = sorted({root.reads[move] for move in root.broken})
    if len(tables) != 1:
        stop(f"{root.fen}: more than one broken table")
    text.append(f"    a search that probes every legal root move reads {tables[0]} for "
                f"{len(root.broken)} of them. The table is reported, never read as a result "
                f"(D135), and fisher ends with one info string (D130):")
    text.append(f"    < info string tablebase failed: {tables[0]} has a bad magic number; exiting")
    text.append("    and sends neither record of the session.")


def account(root, depths, text):
    """Every root move of a root, best rank first, then those with no result."""
    board = root.board
    text.append(f"root {root.fen}")
    at_root = ("no table" if root.at_root is None
               else f"WDL {root.at_root[0]}, DTZ {root.at_root[1]}")
    if root.broken:
        table, = sorted({root.reads[move] for move in root.broken})
        magic = " ".join(f"{byte:02x}" for byte in (ROOT / table).read_bytes()[:4])
        text.append(f"    {at_root} for the color to move; {len(root.legal)} root moves; "
                    f"{root.pieces} pieces, and the largest table loaded has "
                    f"{root.tables.largest}")
        text.append(f"    {len(root.broken)} root moves read {table}, the first table of that "
                    f"name in the SyzygyPath. Its first four bytes are {magic}, not the WDL "
                    f"magic number {' '.join(f'{byte:02x}' for byte in WDL_MAGIC)}, and both "
                    f"witnesses give an error for the position after each of them. "
                    f"With a list whose eligible root moves read other tables the root is "
                    f"ranked by DTZ, with the DTZ in the rank (rankDTZ): "
                    f"{'yes' if root.rank_dtz else 'no'}; probing below the root at depth 1: no")
        text.append(f"    The WDL, DTZ, rank and table score of each root move below are those "
                    f"of the intact tables of {TABLES} alone; the last field is the table "
                    f"read for the position after it under the session's SyzygyPath.")
    elif root.missing:
        text.append(f"    {at_root} for the color to move; {len(root.legal)} root moves; "
                    f"{root.pieces} pieces, and the largest table loaded has "
                    f"{root.tables.largest}")
        text.append(f"    The pieces after "
                    f"{sum(root.reads[m] is None for m in root.legal)} root moves have a "
                    f"table in no directory loaded. For {len(root.missing)} of them "
                    f"({' or '.join(root.absent)}, as the witnesses name it) the witnesses "
                    f"give no result. For the other "
                    f"{sum(root.reads[m] is None for m in root.rank)} they give one all the "
                    f"same, where a capture that wins decides the probe before that table is "
                    f"read. With every legal root move, root_probe and root_probe_wdl fail "
                    f"and the root is not ranked. "
                    f"With a list whose eligible root moves all have a result it is ranked by "
                    f"DTZ, with the DTZ in the rank (rankDTZ): "
                    f"{'yes' if root.rank_dtz else 'no'}; probing below the root at depth 1: no")
    else:
        text.append(f"    {at_root} for the color to move; "
                    f"{len(root.legal)} root moves; ranked by DTZ, with the DTZ in the rank "
                    f"(rankDTZ): {'yes' if root.rank_dtz else 'no'}; probing below the root: no")
    text.append("    root move: WDL and DTZ after it (for the other color), root_probe's dtz, "
                "tablebase rank, table score (D154), whether nothing is played past the "
                "horizon after it, then the reference's score and variation below it at each depth")
    rows = root.intact or root.rows
    for move in sorted(root.legal, key=lambda m: (m in root.unasked,
                                                  -rows[m][5] if m in rows else 0)):
        scores = "; ".join(
            f"depth {d} {reference.uci_score(root.below(d)[move][0])} pv "
            + (" ".join(m.uci() for m in root.below(d)[move][1]) if root.below(d)[move][1] else "{pv}")
            for d in depths)
        if move in root.missing:
            text.append(f"    {move.uci()}: no result, quiet "
                        f"{'yes' if quiet_after(board, move) else 'no'}; {scores}")
            continue
        _, zeroing, child_wdl, child_dtz, dtz, rank, _ = rows[move]
        reads = ""
        if root.broken:
            reads = (f"; reads {root.reads[move]}"
                     + (": error" if move in root.broken else ": the same result"))
        text.append(
            f"    {move.uci()}: WDL {child_wdl} DTZ {child_dtz}"
            f"{' (resets the halfmove clock)' if zeroing else ''}, dtz {dtz}, rank {rank}, "
            f"cp {table_score(rank)}, quiet {'yes' if quiet_after(board, move) else 'no'}; "
            f"{scores}{reads}")
    text.append("")


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    probe = sys.argv[1]
    sessions = {name: session_records(name) for name in SESSIONS}

    reference.PAST_THE_HORIZON = True
    reference.EVALUATION = "tables"
    loaded = {}
    for value, (names, _) in PATHS.items():
        directories = [ROOT / name for name in names]
        # Both witnesses read the table of the directory added last, and a
        # SyzygyPath the first found: they get the directories reversed.
        witnesses = search.Witnesses(probe, directories[::-1])
        if any("broken" in name for name in names):
            if ask(witnesses, [chess.Board(BROKEN_CONTROL)]) != [BROKEN]:
                stop(f"{value}: the witnesses do not read the broken table")
        loaded[value] = (witnesses, reference.Tables(directories), directories)
    intact = loaded[TABLES][0]
    text = [
        "The tablebase ranks behind syzygy-fallback.uci, syzygy-ranking.uci,",
        "syzygy-partial-coverage.uci and syzygy-excluded-broken-table.uci (fisher-7vo).",
        f"Values taken on {TAKEN} by syzygy-ranks.py on python-chess {chess.__version__}, with the",
        f"shakmaty-syzygy probe of ../syzygy/shakmaty-probe and the tables of {TABLES}, or",
        "those a session names under its heading. The two witnesses agree on every position",
        "asked, on those with no result or a broken table too. The scores below a root move are those of",
        "../syzygy/search/reference.py --past-the-horizon --evaluation=tables.",
        "A rank is Stockfish 19's root_probe rank (MAX_DTZ is 262144).",
        "",
    ]
    roots = {}
    goes = 0
    for name, records in sessions.items():
        value = records[0][len(PATH_OPTION):]
        if (not records[0].startswith(PATH_OPTION) or value not in PATHS
                or records[1] != PATHS[value][1]):
            stop(f"{name} does not start by setting SyzygyPath to tables known here")
        if records[-2:] != [QUIT_RECORD, "! exit"]:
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
            if record.startswith(MULTIPV_OPTION):
                multipv = int(record.rsplit(" ", 1)[1])
            elif record.startswith(FEN_RECORD):
                fen = record[len(FEN_RECORD):]
                if (value, fen) not in roots:
                    roots[value, fen] = Root(fen, witnesses, tables, directories, intact)
                root = roots[value, fen]
                account(root, (1,) if root.through_list else (1, 2), text)
            elif record.startswith(GO_RECORD):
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
