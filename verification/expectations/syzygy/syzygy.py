"""Produces the table results and the broken copies in verification/expectations/syzygy/.

Written by fisher-wkh.1 on 2026-11-30 on python-chess 1.11.2 and
shakmaty-syzygy 0.28.1, by an author who implements none of fisher-wkh's
other slices (fisher-r6y D134). Every WDL and DTZ comes from python-chess's
chess.syzygy and from shakmaty-syzygy, and a value is written only where
the two agree (D131); nothing comes from fisher. Run from this directory:

    python3 -I syzygy.py published <probe> <endgame.epd> <chess.csv> <dir>...
    python3 -I syzygy.py random <probe> <dir>...
    python3 -I syzygy.py needed <probe> <chess.csv> <five> <candidates>
    python3 -I syzygy.py broken <probe>
    python3 -I syzygy.py replay

<probe> is the shakmaty-probe binary built from shakmaty-probe/. Each <dir>
is a directory of tables: ../../fixtures/syzygy, and for 5 to 7 pieces the
directory scripts/maintenance/fetch-syzygy filled. <endgame.epd> and <chess.csv> are the
two published suites; their sha256 is checked before they are read (see
README.md). Any disagreement between the witnesses, or with a published
value, prints every position concerned and writes nothing.
"""

import hashlib
import os
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COMMITTED = ROOT / "verification/fixtures" / "syzygy"
BROKEN = COMMITTED / "broken"
DATE = "2026-11-30"
WITNESSES = (
    f"python-chess {chess.__version__} (chess.syzygy) and shakmaty-syzygy "
    "0.28.1 with shakmaty 0.30.3 (shakmaty-probe/)"
)

ENDGAME_EPD_SHA256 = "0c9c03315a05cdffb1cbbadc8e75f6501dcbd0c92f2751d901deb17e97030d83"
CHESS_CSV_SHA256 = "86b310d9ba2fe0de0b47df1c534633b95ed5e17f5c8f2c767f6838b3e623cc57"

COLUMNS_PUBLISHED = (
    "id\tfen\tside\twdl\tdtz\tpublished-wdl\tpublished-dtz\tdtz-table\tdtz-probe")
COLUMNS_RANDOM = "id\tfen\tside\twdl\tdtz\tkind\tdtz-table\tdtz-probe\tgame\tply"

RANDOM_COUNT = 1000
TERMINAL_COUNT = 50
EN_PASSANT_COUNT = 100
CURSED_COUNT = 25
SEED = 20261130


def pieces(board):
    return chess.popcount(board.occupied)


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def open_tables(directories):
    tables = chess.syzygy.Tablebase()
    for directory in directories:
        tables.add_directory(str(directory))
    return tables


def probe_python(tables, board):
    return tables.probe_wdl(board), tables.probe_dtz(board)


def probe_shakmaty(probe, directories, fens):
    """Returns shakmaty-syzygy's (wdl, dtz) for each FEN, as text."""
    result = subprocess.run(
        [str(probe), *map(str, directories)],
        input="".join(fen + "\n" for fen in fens),
        capture_output=True, text=True, check=True)
    answers = {}
    for line in result.stdout.splitlines():
        fen, wdl, dtz = line.split("\t")
        answers[fen] = (wdl, dtz)
    return answers


def dtz_table(tables, board):
    """Which side to move the DTZ table of the position's material stores.

    File metadata, not an expected value: `both` for a table whose two sides
    have the same pieces, `this` when the file stores the position's side to
    move, and `other` when it stores only the other side. Read from the
    table header by python-chess's own DTZ reader. A row labelled `other`
    does not by itself make a probe search one ply: see dtz_probe.
    """
    table = tables.dtz[chess.syzygy.calc_key(board)]
    table.init_table_dtz()
    if table.symmetric:
        return "both"
    _, success = table._probe_dtz_table(board, 2)
    return "other" if success == -1 else "this"


def dtz_probe(tables, board):
    """How python-chess's DTZ probe of board uses the DTZ table at the root.

    Traced by instrumenting python-chess while it probes: `none` when the
    root never reads the DTZ table (a draw, or a result the WDL probe or a
    zeroing move settles), `table` when the root reads its DTZ from the
    table, and `one-ply` when the root's read finds that the table stores
    only the other side to move, so the probe plays each move and probes
    the positions after it. Not an expected value either; it marks the rows
    on which a reader's one-ply fallback runs at the root.
    """
    tablebase = chess.syzygy.Tablebase
    no_ep, table_read = tablebase.probe_dtz_no_ep, tablebase.probe_dtz_table
    depth = [0]
    root = []

    def traced_no_ep(self, position):
        depth[0] += 1
        try:
            return no_ep(self, position)
        finally:
            depth[0] -= 1

    def traced_table_read(self, position, wdl):
        result = table_read(self, position, wdl)
        if depth[0] == 1:
            root.append(result[1])
        return result

    tablebase.probe_dtz_no_ep = traced_no_ep
    tablebase.probe_dtz_table = traced_table_read
    try:
        tables.probe_dtz(board)
    finally:
        tablebase.probe_dtz_no_ep = no_ep
        tablebase.probe_dtz_table = table_read
    if not root:
        return "none"
    (success,) = root
    return "one-ply" if success == -1 else "table"


def witnesses_agree(rows, tables, probe, directories):
    """Probes every row with both witnesses and returns the disagreements."""
    answers = probe_shakmaty(probe, directories, [row["fen"] for row in rows])
    disagreements = []
    for row in rows:
        board = chess.Board(row["fen"])
        try:
            python = probe_python(tables, board)
        except KeyError as error:
            python = (f"error {error}", f"error {error}")
        shakmaty = answers[row["fen"]]
        if (str(python[0]), str(python[1])) != shakmaty:
            disagreements.append(
                f"{row['id']}\t{row['fen']}\tpython-chess {python}\tshakmaty-syzygy {shakmaty}")
            continue
        row["wdl"], row["dtz"] = python
        row["side"] = "w" if board.turn else "b"
        row["dtz-table"] = dtz_table(tables, board)
        row["dtz-probe"] = dtz_probe(tables, board)
        if row["dtz-probe"] == "one-ply" and row["dtz-table"] != "other":
            disagreements.append(f"{row['id']}\t{row['fen']}\tone-ply with dtz-table {row['dtz-table']}")
    return disagreements


def write(path, header, columns, rows):
    with path.open("w", encoding="utf-8") as stream:
        stream.write(header)
        stream.write(columns + "\n")
        names = columns.split("\t")
        for row in rows:
            stream.write("\t".join(str(row[name]) for name in names) + "\n")
    print(f"{path.name}: {len(rows)} positions")


def stop(problems):
    for problem in problems:
        print(problem, file=sys.stderr)
    print(f"{len(problems)} positions disagree; nothing written", file=sys.stderr)
    sys.exit(1)


# The published suites.

def read_endgame_epd(path):
    rows = []
    for number, line in enumerate(Path(path).read_text().splitlines(), 1):
        if not line.strip():
            continue
        board, operations = chess.Board.from_epd(line)
        rows.append({
            "id": f"endgame.epd:{number}",
            "fen": board.fen(),
            "published-wdl": operations["wdl"],
            "published-dtz": operations["dtz"],
        })
    return rows


def read_chess_csv(path):
    rows = []
    for number, line in enumerate(Path(path).read_text().splitlines(), 1):
        if number == 1:
            if line != "epd,wdl,dtz":
                raise SystemExit(f"{path}: unexpected header {line!r}")
            continue
        epd, wdl, dtz = line.split(",")
        board = chess.Board(epd + " 0 1")
        rows.append({
            "id": f"chess.csv:{number}",
            "fen": board.fen(),
            "published-wdl": int(wdl),
            "published-dtz": int(dtz),
        })
    return rows


def published(probe, endgame_epd, chess_csv, directories):
    for path, expected in ((endgame_epd, ENDGAME_EPD_SHA256), (chess_csv, CHESS_CSV_SHA256)):
        if sha256(path) != expected:
            raise SystemExit(f"{path}: sha256 {sha256(path)}, expected {expected}")
    rows = read_endgame_epd(endgame_epd) + read_chess_csv(chess_csv)
    for row in rows:
        board = chess.Board(row["fen"])
        if not board.is_valid() or board.castling_rights:
            raise SystemExit(f"{row['id']}: not a position the tables hold: {row['fen']}")
    tables = open_tables(directories)
    problems = witnesses_agree(rows, tables, probe, directories)
    for row in rows:
        if "wdl" in row and (row["wdl"], row["dtz"]) != (row["published-wdl"], row["published-dtz"]):
            problems.append(
                f"{row['id']}\t{row['fen']}\twitnesses {row['wdl']} {row['dtz']}\t"
                f"published {row['published-wdl']} {row['published-dtz']}")
    if problems:
        stop(problems)
    header = (
        f"# Written by fisher-wkh.1 on {DATE} with syzygy.py published, from\n"
        f"# python-chess v1.11.2 data/endgame.epd (sha256 {ENDGAME_EPD_SHA256}) and\n"
        f"# shakmaty-syzygy 0.28.1 tests/chess.csv (sha256 {CHESS_CSV_SHA256}).\n"
        f"# wdl and dtz: {WITNESSES}, which agree on every row, and with the\n"
        "# published values. See README.md for the columns.\n"
    )
    groups = (("published-3-4.tsv", (3, 4)), ("published-5.tsv", (5,)), ("published-6-7.tsv", (6, 7)))
    for name, counts in groups:
        chosen = [row for row in rows if pieces(chess.Board(row["fen"])) in counts]
        write(HERE / name, header, COLUMNS_PUBLISHED, chosen)


# Random positions.
#
# Every random position is reached by a game of legal moves from the
# starting position, and the game is kept in random-games.tsv, so that each
# row can be replayed: the row's `game` and `ply` say which game and how many
# of its moves. A game stops as soon as python-chess says it is over
# (checkmate, stalemate, insufficient material, the seventy-five-move rule or
# a fifth occurrence), so no move is played after the game has ended.

GAMES = "random-games.tsv"
COLUMNS_GAMES = "game\tmoves"
COUNTS = (3, 4, 5)
SAMPLE = 0.25     # chance that a visited position becomes a `random` row
PER_GAME = 8      # `random` rows kept from one game, for each piece count
STAY = 60         # plies a game lingers at a piece count that still needs rows
KIND_ORDER = ("random", "checkmate", "stalemate", "en-passant-matters",
              "en-passant", "cursed-win", "blessed-loss")


class Quotas:
    """How many rows of each kind each piece count still needs."""

    def __init__(self):
        self.left = {}
        for count in COUNTS:
            for turn in (chess.WHITE, chess.BLACK):
                self.left[count, "random", turn] = RANDOM_COUNT // 2
                self.left[count, "checkmate", turn] = TERMINAL_COUNT // 2
                self.left[count, "stalemate", turn] = TERMINAL_COUNT // 2
                if count >= 4:
                    self.left[count, "en-passant", turn] = EN_PASSANT_COUNT // 2
            if count >= 4:
                self.left[count, "matters", None] = EN_PASSANT_COUNT // 2
            if count >= 5:
                self.left[count, "cursed-win", None] = CURSED_COUNT
                self.left[count, "blessed-loss", None] = CURSED_COUNT

    def needs(self, count, kind, turn=None):
        return self.left.get((count, kind, turn), 0) > 0

    def needs_count(self, count):
        return any(left > 0 for (c, _, _), left in self.left.items() if c == count)

    def done(self):
        return not any(self.left.values())

    def en_passant_room(self, count, matters):
        """Whether one more en passant row fits, keeping room for those that matter."""
        if matters:
            return True
        total = sum(self.left.get((count, "en-passant", t), 0) for t in (chess.WHITE, chess.BLACK))
        return total - 1 >= self.left[count, "matters", None]

    def take(self, count, kind, turn):
        if kind in ("en-passant", "en-passant-matters"):
            self.left[count, "en-passant", turn] -= 1
            if kind == "en-passant-matters" and self.left[count, "matters", None] > 0:
                self.left[count, "matters", None] -= 1
        elif kind in ("cursed-win", "blessed-loss"):
            self.left[count, kind, None] -= 1
        else:
            self.left[count, kind, turn] -= 1


def table_fen(board):
    """The FEN of board with a halfmove clock of 0 and a fullmove number of 1."""
    fields = board.fen().split(" ")
    return " ".join(fields[:4] + ["0", "1"])


def en_passant_matters(tables, board):
    """Whether ignoring the en passant capture changes the WDL or DTZ."""
    without = board.copy(stack=False)
    without.ep_square = None
    if not without.is_valid():
        return True
    return probe_python(tables, board) != probe_python(tables, without)


def special_kind(tables, quotas, board, seen):
    """The kind of row board would give if a hunt still needs it, or None.

    Called on the position after a candidate move: a checkmate, a stalemate,
    a position with a legal en passant capture (so the move was a double
    push), or with 5 pieces a cursed win or a blessed loss.
    """
    count = pieces(board)
    turn = board.turn
    if count not in COUNTS or board.castling_rights or table_fen(board) in seen:
        return None
    if board.is_checkmate():
        return "checkmate" if quotas.needs(count, "checkmate", turn) else None
    if board.is_stalemate():
        return "stalemate" if quotas.needs(count, "stalemate", turn) else None
    if board.has_legal_en_passant():
        if not quotas.needs(count, "en-passant", turn):
            return None
        matters = en_passant_matters(tables, board)
        if not quotas.en_passant_room(count, matters):
            return None
        return "en-passant-matters" if matters else "en-passant"
    if count == 5 and (quotas.needs(5, "cursed-win") or quotas.needs(5, "blessed-loss")):
        wdl = tables.probe_wdl(board)
        if wdl == 1 and quotas.needs(5, "cursed-win"):
            return "cursed-win"
        if wdl == -1 and quotas.needs(5, "blessed-loss"):
            return "blessed-loss"
    return None


def special_move(rng, tables, quotas, board, seen, pair):
    """A legal move into a position a hunt still needs, and its kind."""
    if pieces(board) > max(COUNTS) + 1:
        return None, None
    moves = list(board.legal_moves)
    rng.shuffle(moves)
    for move in moves:
        if (pair is not None and move.from_square == pair.waiting
                and pair.kept(board, pair.waiting) and pieces(board) != pair.target):
            continue
        board.push(move)
        try:
            kind = special_kind(tables, quotas, board, seen)
        finally:
            board.pop()
        if kind:
            return move, kind
    return None, None


def pressing_move(rng, tables, board):
    """A move that keeps a win without a capture and brings checkmate nearest.

    Among the moves that are not captures and after which the other color
    still loses, one with the smallest DTZ after it, a checkmate first. None
    when the side to move does not win, or every such move is a capture.
    """
    if board.castling_rights or tables.probe_wdl(board) != 2:
        return None
    scored = []
    for move in board.legal_moves:
        if board.is_capture(move):
            continue
        board.push(move)
        try:
            if board.is_checkmate():
                scored.append((0, move))
            elif tables.probe_wdl(board) == -2:
                scored.append((-tables.probe_dtz(board), move))
        finally:
            board.pop()
    if not scored:
        return None
    best = min(score for score, _ in scored)
    return rng.choice([move for score, move in scored if score == best])


class PawnPair:
    """A plan for one game: keep two pawns for an en passant capture.

    The capturing color's pawn on `file` walks to its fifth rank, the other
    color's pawn on a neighbouring file stays on its starting square, and
    neither color captures either pawn. Once the game is down to `target`
    pieces, the double push of the waiting pawn is a move special_move finds. The
    plan only chooses among legal moves; when it leaves none, any legal
    move is played.
    """

    def __init__(self, rng, target):
        self.target = target
        self.capturer = rng.choice((chess.WHITE, chess.BLACK))
        self.file = rng.randrange(8)
        self.other = rng.choice([f for f in (self.file - 1, self.file + 1) if 0 <= f < 8])
        self.waiting = chess.square(self.other, 6 if self.capturer == chess.WHITE else 1)
        self.fifth = 4 if self.capturer == chess.WHITE else 3

    def kept(self, board, square):
        piece = board.piece_at(square)
        if piece is None or piece.piece_type != chess.PAWN:
            return False
        if square == self.waiting:
            return piece.color != self.capturer
        return piece.color == self.capturer and chess.square_file(square) == self.file

    def allowed(self, board, move):
        if self.kept(board, move.to_square):
            return False
        if move.from_square == self.waiting and self.kept(board, self.waiting):
            return False
        if self.kept(board, move.from_square):
            # The capturing pawn only steps straight ahead, up to its fifth rank.
            ahead = 8 if self.capturer == chess.WHITE else -8
            rank = chess.square_rank(move.to_square)
            return (move.to_square - move.from_square == ahead and not move.promotion
                    and (rank <= self.fifth if self.capturer == chess.WHITE else rank >= self.fifth))
        return True

    def ready(self, board):
        """Whether the game is at the target count with both pawns in place."""
        return (pieces(board) == self.target and self.kept(board, self.waiting)
                and any(self.kept(board, square)
                        for square in chess.SquareSet(chess.BB_FILES[self.file])))

    def step(self, board, moves):
        """The capturing pawn's step forward, if it has one."""
        return [move for move in moves if self.kept(board, move.from_square)
                and move.from_square != self.waiting and self.allowed(board, move)]


def ordinary_move(rng, tables, quotas, board, lingered, keeps_pawns, pair):
    """A random legal move, steered towards the rows still needed.

    On the way down, mostly a capture, and in a game that keeps pawns a
    capture of a piece before a capture of a pawn. At a piece count that
    still needs rows, mostly not a capture; while that count needs
    checkmates, the winning color often presses for checkmate, and while it
    needs en passant positions, a game may follow a PawnPair plan. Every
    move is legal, so the game stays a game.
    """
    moves = list(board.legal_moves)
    if pair is not None:
        moves = [move for move in moves if pair.allowed(board, move)] or moves
        steps = pair.step(board, moves)
        if steps and rng.random() < 0.5:
            return rng.choice(steps)
    captures = [move for move in moves if board.is_capture(move)]
    count = pieces(board)
    linger = count in COUNTS and quotas.needs_count(count) and lingered[count] < STAY
    if pair is not None and pair.ready(board) and lingered[count] < 3 * STAY:
        linger = True
    if linger:
        if quotas.needs(count, "checkmate", not board.turn) and rng.random() < 0.7:
            move = pressing_move(rng, tables, board)
            if move is not None:
                return move
    if captures and rng.random() < (0.05 if linger else 0.8):
        if keeps_pawns and count > max(COUNTS):
            pieces_taken = [m for m in captures
                            if board.piece_type_at(m.to_square) not in (None, chess.PAWN)]
            captures = pieces_taken or captures
        return rng.choice(captures)
    quiet = [move for move in moves if not board.is_capture(move)]
    return rng.choice(quiet or moves)


def sampled(rng, quotas, board, seen, kept):
    """Whether the position after an ordinary move becomes a `random` row."""
    count = pieces(board)
    return (count in COUNTS
            and not board.castling_rights
            and quotas.needs(count, "random", board.turn)
            and kept[count] < PER_GAME
            and not board.is_checkmate()
            and not board.is_stalemate()
            and not board.has_legal_en_passant()
            and table_fen(board) not in seen
            and rng.random() < SAMPLE)


def play_games(rng, tables):
    """Plays random games from the starting position until every quota is met."""
    quotas = Quotas()
    rows = {count: [] for count in COUNTS}
    games = []
    seen = set()
    while not quotas.done():
        number = len(games) + 1
        board = chess.Board()
        lingered = {count: 0 for count in COUNTS}
        kept = {count: 0 for count in COUNTS}
        keeps_pawns = rng.random() < 0.5
        # A pawn pair, aimed at a piece count in proportion to the en
        # passant rows it still needs.
        needed = [c for c in COUNTS for t in (chess.WHITE, chess.BLACK)
                  for _ in range(quotas.left.get((c, "en-passant", t), 0))]
        pair = PawnPair(rng, rng.choice(needed)) if needed and rng.random() < 0.8 else None
        last = 0
        while not board.is_game_over():
            count = pieces(board)
            if count < min(COUNTS) or (count <= max(COUNTS) and not any(
                    quotas.needs_count(c) for c in COUNTS if c <= count)):
                break
            move, kind = special_move(rng, tables, quotas, board, seen, pair)
            if move is None:
                move = ordinary_move(rng, tables, quotas, board, lingered, keeps_pawns, pair)
            board.push(move)
            count = pieces(board)
            if count in lingered:
                lingered[count] += 1
            if kind is None and sampled(rng, quotas, board, seen, kept):
                kind = "random"
                kept[count] += 1
            if kind:
                fen = table_fen(board)
                seen.add(fen)
                quotas.take(count, kind, board.turn)
                rows[count].append({"fen": fen, "kind": kind, "game": number, "ply": board.ply()})
                last = board.ply()
        if last:
            games.append({"game": number, "moves": [m.uci() for m in board.move_stack[:last]]})
    for count in COUNTS:
        rows[count].sort(key=lambda row: KIND_ORDER.index(row["kind"]))
        for index, row in enumerate(rows[count], 1):
            row["id"] = f"random-{count}:{index}"
    return rows, games


def replay(rows, games):
    """Replays every row from its game; returns the rows that do not match."""
    moves = {int(game["game"]): game["moves"] for game in games}
    problems = []
    for row in rows:
        board = chess.Board()
        history = moves[int(row["game"])][: int(row["ply"])]
        for uci in history:
            move = chess.Move.from_uci(uci)
            if board.is_game_over() or move not in board.legal_moves:
                problems.append(f"{row['id']}: {uci} is not legal after ply {board.ply()}")
                break
            board.push(move)
        else:
            if len(history) != int(row["ply"]):
                problems.append(f"{row['id']}: game {row['game']} has fewer than {row['ply']} moves")
            elif table_fen(board) != row["fen"]:
                problems.append(f"{row['id']}: replay gives {table_fen(board)}")
            elif board.ep_square is not None and board.has_legal_en_passant():
                pushed = board.peek()
                if not (board.piece_type_at(pushed.to_square) == chess.PAWN
                        and abs(pushed.to_square - pushed.from_square) == 16):
                    problems.append(f"{row['id']}: the last move is not a double push")
    return problems


def read_tsv(path):
    lines = [line for line in path.read_text().splitlines() if not line.startswith("#")]
    names = lines[0].split("\t")
    return [dict(zip(names, line.split("\t"))) for line in lines[1:]]


def random_positions(probe, directories):
    tables = open_tables(directories)
    rng = random.Random(SEED)
    rows, games = play_games(rng, tables)
    for game in games:
        game["moves"] = " ".join(game["moves"])
    problems = []
    for count in COUNTS:
        problems += replay(rows[count], [dict(g, moves=g["moves"].split()) for g in games])
        problems += witnesses_agree(rows[count], tables, probe, directories)
    if problems:
        stop(problems)
    header = (
        f"# Written by fisher-wkh.1 on {DATE} with syzygy.py random (seed\n"
        f"# {SEED}), on python-chess {chess.__version__}. Each position is reached\n"
        f"# by the first `ply` moves of `game` in {GAMES}, from the starting position.\n"
        f"# wdl and dtz: {WITNESSES}, which agree on every row.\n"
        "# See README.md for the columns.\n"
    )
    for count in COUNTS:
        write(HERE / f"random-{count}.tsv", header, COLUMNS_RANDOM, rows[count])
    games_header = (
        f"# Written by fisher-wkh.1 on {DATE} with syzygy.py random (seed {SEED}).\n"
        "# Each game: legal moves in UCI from the starting position, up to the\n"
        "# last position a random-N.tsv row takes from it. See README.md.\n"
    )
    write(HERE / GAMES, games_header, COLUMNS_GAMES, games)


def replay_files():
    """Checks that every committed random row is what its game gives."""
    games = [dict(g, moves=g["moves"].split()) for g in read_tsv(HERE / GAMES)]
    problems = []
    for count in COUNTS:
        problems += replay(read_tsv(HERE / f"random-{count}.tsv"), games)
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        sys.exit(1)
    print("every random row replays from its game")


# Broken copies.

BROKEN_TABLE = "KRvKN"
# Black to move and lost, with no capture for Black: the WDL and DTZ probes
# read the KRvKN tables alone, and the DTZ table holds Black to move, so the
# DTZ probe reads it at the root.
BROKEN_FEN = "8/8/8/1n1R4/8/5K1k/8/8 b - - 0 1"
# The structural error each witness gives, by its normal error path, for
# each structural copy. python-chess raises OSError with this message.
# shakmaty-probe checks the size when it adds the directory, and its main
# returns the error: exit 1, with this line on stderr. It reads the magic
# number only when a probe opens the table, and prints the error in place of
# the value with exit 0. A signal, a panic, another exit code or another
# exception type is not the structural error, whatever its text says.
STRUCTURAL = {
    "truncated": "invalid file size",
    "bad-magic": "invalid magic header",
}
SHAKMATY_TRUNCATED = 'exit 1: Error: Custom { kind: InvalidData, error: "unexpected file size" }'
COLUMNS_BROKEN = ("case\tfile\tbytes\tsha256\tchange\tprobe\tintact\tpython-chess\t"
                  "shakmaty-syzygy\trequired")


def block_of(tables, board, table_class, probe):
    """The byte range of the one compressed block the probe of board reads."""
    seen = []
    original = chess.syzygy.Table.decompress_pairs

    def record(self, d, idx):
        seen.append((self, d, idx))
        return original(self, d, idx)

    table_class.decompress_pairs = record
    try:
        probe(board)
    finally:
        del table_class.decompress_pairs
    (table, d, idx), = seen
    mainidx = idx >> d.idxbits
    litidx = (idx & (1 << d.idxbits) - 1) - (1 << (d.idxbits - 1))
    block = table.read_uint32(d.indextable + 6 * mainidx)
    litidx += table.read_uint16(d.indextable + 6 * mainidx + 4)
    while litidx < 0:
        block -= 1
        litidx += table.read_uint16(d.sizetable + 2 * block) + 1
    while litidx > table.read_uint16(d.sizetable + 2 * block):
        litidx -= table.read_uint16(d.sizetable + 2 * block) + 1
        block += 1
    start = d.data + (block << d.blocksize)
    return block, start, start + (1 << d.blocksize)


def python_answers(directory, board, shown=None):
    """python-chess's WDL and DTZ of board with the tables of directory alone.

    An exception is written as its type and message, with directory written
    as shown. The type is the builtin's bare name, or the module and name of
    any other class, so a subclass never passes for OSError.
    """
    answers = []
    for probe in ("probe_wdl", "probe_dtz"):
        try:
            with chess.syzygy.open_tablebase(str(directory)) as copy:
                answers.append(str(getattr(copy, probe)(board)))
        except Exception as error:  # noqa: BLE001  checked against STRUCTURAL below
            kind = type(error)
            name = (kind.__name__ if kind.__module__ == "builtins"
                    else f"{kind.__module__}.{kind.__qualname__}")
            message = str(error)
            if shown is not None:
                message = message.replace(str(directory), shown)
            answers.append(f"{name}: {message}")
    return answers


def shakmaty_answers(probe, directory, fen):
    """shakmaty-syzygy's WDL and DTZ of fen with the tables of directory alone.

    A run that does not exit 0 is written as `exit <code>: <stderr>`, where a
    negative code is the signal that ended it.
    """
    result = subprocess.run(
        [str(probe), str(directory)], input=fen + "\n", capture_output=True, text=True)
    fields = result.stdout.rstrip("\n").split("\t")
    if result.returncode == 0 and len(fields) == 3 and fields[0] == fen:
        return fields[1:]
    failure = f"exit {result.returncode}: {result.stderr.strip()}"
    if result.returncode == 0:
        failure += f" (stdout {result.stdout!r})"
    return [failure, failure]


def broken_copies(data, start):
    """The three broken copies of one table, and what each changes."""
    # Cut one byte before the block the probe reads: the size is no longer
    # 16 more than a multiple of 64, and the block is gone.
    truncated = data[: start - 1]
    if len(truncated) % 64 == 16:
        raise SystemExit("the cut must break the size rule")
    flipped = bytearray(data)
    flipped[start] ^= 0xFF
    return {
        "truncated": (truncated, f"the first {len(truncated)} bytes only"),
        "bad-magic": (bytes([data[0] ^ 0xFF]) + data[1:], "byte 0 XOR 0xFF"),
        "flipped-byte": (bytes(flipped), f"byte {start} XOR 0xFF"),
    }


def structural_errors(case, kind, shown, content):
    """The exact text of each witness's structural error for one copy.

    shown is the copy's path as python_answers writes it, and content the
    broken table's bytes.
    """
    python = (f"OSError: {STRUCTURAL[case]}: ensure {shown!r} is a valid "
              "syzygy tablebase file")
    if case == "truncated":
        return python, SHAKMATY_TRUNCATED
    magic = ", ".join(f"{byte:x}" for byte in content[:4])
    return python, (f"error failed to probe {kind} table {BROKEN_TABLE}: "
                    f"invalid magic header bytes: [{magic}]")


def check_broken(case, kind, probe_name, intact, python, shakmaty, expected=None):
    """What fisher must give, or the reason the witnesses' answers are refused.

    expected is the pair structural_errors gives, for a structural copy. Each
    witness must give exactly that error, or, on a probe that does not read
    the broken table, the intact value; shakmaty-probe may also stop when it
    adds a truncated table, but only with SHAKMATY_TRUNCATED.
    """
    affected = (kind == "wdl" or probe_name == "dtz")
    if case in STRUCTURAL:
        python_error, shakmaty_error = expected
        if affected or shakmaty == SHAKMATY_TRUNCATED:
            if shakmaty != shakmaty_error:
                return None, f"shakmaty-syzygy: {shakmaty}, not {shakmaty_error}"
        elif shakmaty != intact:
            return None, f"shakmaty-syzygy: {shakmaty}, intact {intact}"
        if affected and python != python_error:
            return None, f"python-chess: {python}, not {python_error}"
        if not affected and python != intact:
            return None, f"python-chess: {python}, intact {intact}"
        return ("error" if affected else f"{intact} or error"), None
    # The flipped byte: both witnesses must read the same number, and the
    # intact one where the flipped table is not the one probed.
    if python != shakmaty or not python.lstrip("-").isdigit():
        return None, f"python-chess {python}, shakmaty-syzygy {shakmaty}"
    if not affected:
        return (intact, None) if python == intact else (None, f"{python}, intact {intact}")
    if python == intact:
        return None, f"the flipped byte leaves {python}, so the copy shows nothing"
    return "not detected (D135)", None


def broken(probe):
    board = chess.Board(BROKEN_FEN)
    if any(board.is_capture(move) for move in board.legal_moves):
        raise SystemExit("the broken copies' position must have no capture")
    tables = open_tables([COMMITTED])
    if dtz_probe(tables, board) != "table":
        raise SystemExit("the DTZ probe of the broken copies' position must read the table")
    sources = {kind: COMMITTED / f"{BROKEN_TABLE}.{ext}" for kind, ext in (("wdl", "rtbw"), ("dtz", "rtbz"))}
    blocks = {
        "wdl": block_of(tables, board, chess.syzygy.WdlTable, tables.probe_wdl),
        "dtz": block_of(tables, board, chess.syzygy.DtzTable, tables.probe_dtz),
    }
    tables.close()

    # The intact tables, with both witnesses, alone in a directory.
    problems = []
    with tempfile.TemporaryDirectory() as directory:
        for source in sources.values():
            shutil.copy(source, directory)
        intact = python_answers(directory, board)
        if intact != shakmaty_answers(probe, directory, BROKEN_FEN) or intact[0] != "-2":
            raise SystemExit(f"the intact {BROKEN_TABLE} tables: python-chess {intact}, "
                             f"shakmaty-syzygy {shakmaty_answers(probe, directory, BROKEN_FEN)}")

    lines = [
        f"# Written by fisher-wkh.1 on {DATE} with syzygy.py broken, from\n",
        *(f"# verification/fixtures/syzygy/{source.name} (sha256 {sha256(source)}, "
          f"{source.stat().st_size} bytes).\n" for source in sources.values()),
        f"# Position probed: {BROKEN_FEN}; intact WDL {intact[0]} and DTZ {intact[1]},\n",
        "# from both witnesses with the intact tables alone. Its WDL probe reads\n",
        f"# block {blocks['wdl'][0]} of the WDL table (bytes {blocks['wdl'][1]} to "
        f"{blocks['wdl'][2] - 1}), and its DTZ probe\n",
        f"# block {blocks['dtz'][0]} of the DTZ table (bytes {blocks['dtz'][1]} to "
        f"{blocks['dtz'][2] - 1}). Each directory holds one\n",
        "# broken table and the other table of the pair intact. See README.md.\n",
        COLUMNS_BROKEN + "\n",
    ]
    # Every copy is made and probed in a staging directory beside BROKEN.
    # BROKEN and broken.tsv are replaced only once every probe passes, so a
    # failure leaves the committed files as they were.
    with tempfile.TemporaryDirectory(prefix=".broken-", dir=COMMITTED) as staging:
        staging = Path(staging)
        shown = str(BROKEN.relative_to(ROOT))
        for kind, source in sources.items():
            block, start, _ = blocks[kind]
            for case, (content, change) in broken_copies(source.read_bytes(), start).items():
                if case == "flipped-byte":
                    change += f", the first byte of block {block}"
                directory = staging / "broken" / f"{kind}-{case}"
                directory.mkdir(parents=True)
                for other in sources.values():
                    shutil.copy(other, directory)
                (directory / source.name).write_bytes(content)
                python = python_answers(directory, board, f"{shown}/{kind}-{case}")
                shakmaty = shakmaty_answers(probe, directory, BROKEN_FEN)
                expected = None
                if case in STRUCTURAL:
                    expected = structural_errors(
                        case, kind, f"{shown}/{kind}-{case}/{source.name}", content)
                for index, probe_name in enumerate(("wdl", "dtz")):
                    required, problem = check_broken(
                        case, kind, probe_name, intact[index], python[index],
                        shakmaty[index], expected)
                    if problem:
                        problems.append(f"{kind}-{case} {probe_name}: {problem}")
                        continue
                    lines.append(
                        f"{kind}-{case}\t{source.name}\t{len(content)}\t"
                        f"{hashlib.sha256(content).hexdigest()}\t{change}\t{probe_name}\t"
                        f"{intact[index]}\t{python[index]}\t{shakmaty[index]}\t{required}\n")
        if problems:
            stop(problems)
        (staging / "broken.tsv").write_text("".join(lines))
        if BROKEN.exists():
            os.replace(BROKEN, staging / "old")
        os.replace(staging / "broken", BROKEN)
        os.replace(staging / "broken.tsv", HERE / "broken.tsv")
    print("".join(lines), end="")


# The 6 and 7 piece tables the published positions need.

def needed(probe, chess_csv, five, candidates):
    """Prints the tables beyond 5 pieces that each published position needs.

    Starts each position from the committed set and the 5-piece set in
    <five> alone, probes it with both witnesses, and adds from <candidates>
    every table a witness says is missing, until both answer.
    """
    import re
    rows = [row for row in read_chess_csv(chess_csv) if pieces(chess.Board(row["fen"])) > 5]
    for row in rows:
        extra = []
        while True:
            with tempfile.TemporaryDirectory() as directory:
                for name in extra:
                    (Path(directory) / name).symlink_to(Path(candidates).resolve() / name)
                directories = [COMMITTED, Path(five).resolve(), Path(directory)]
                tables = open_tables(directories)
                missing = None
                try:
                    probe_python(tables, chess.Board(row["fen"]))
                except chess.syzygy.MissingTableError as error:
                    kind, key = re.search(r"(wdl|dtz) table (\w+)", str(error)).groups()
                    missing = key + (".rtbw" if kind == "wdl" else ".rtbz")
                finally:
                    tables.close()
                if missing is None:
                    answer = probe_shakmaty(probe, directories, [row["fen"]])[row["fen"]]
                    found = re.search(r"missing (wdl|dtz) table (\w+)", " ".join(answer))
                    if found:
                        kind, key = found.groups()
                        missing = key + (".rtbw" if kind == "wdl" else ".rtbz")
                    elif any(value.startswith("error") for value in answer):
                        raise SystemExit(f"{row['id']}: shakmaty-syzygy: {answer}")
            if missing is None:
                break
            if missing in extra:
                raise SystemExit(f"{row['id']}: {missing} is still missing")
            extra.append(missing)
        print(f"{row['id']}\t{row['fen']}\t{' '.join(sorted(extra))}")


def main(arguments):
    if not arguments:
        print(__doc__, file=sys.stderr)
        return 2
    command, rest = arguments[0], arguments[1:]
    if command == "published" and len(rest) >= 4:
        published(Path(rest[0]).resolve(), rest[1], rest[2], [Path(d).resolve() for d in rest[3:]])
    elif command == "random" and len(rest) >= 2:
        random_positions(Path(rest[0]).resolve(), [Path(d).resolve() for d in rest[1:]])
    elif command == "needed" and len(rest) == 4:
        needed(Path(rest[0]).resolve(), rest[1], rest[2], rest[3])
    elif command == "replay" and not rest:
        replay_files()
    elif command == "broken" and len(rest) == 1:
        broken(Path(rest[0]).resolve())
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
