"""Produces the table results and the broken copies in expectations/syzygy/.

Written by fisher-wkh.1 on 2026-11-30 on python-chess 1.11.2 and
shakmaty-syzygy 0.28.1, by an author who implements none of fisher-wkh's
other slices (fisher-r6y D134). Every WDL and DTZ comes from python-chess's
chess.syzygy and from shakmaty-syzygy, and a value is written only where
the two agree (D131); nothing comes from fisher. Run from this directory:

    python3 -I syzygy.py published <probe> <endgame.epd> <chess.csv> <dir>...
    python3 -I syzygy.py random <probe> <dir>...
    python3 -I syzygy.py needed <probe> <chess.csv> <five> <candidates>
    python3 -I syzygy.py broken <probe>

<probe> is the shakmaty-probe binary built from shakmaty-probe/. Each <dir>
is a directory of tables: ../../test-data/syzygy, and for 5 to 7 pieces the
directory scripts/fetch-syzygy filled. <endgame.epd> and <chess.csv> are the
two published suites; their sha256 is checked before they are read (see
README.md). Any disagreement between the witnesses, or with a published
value, prints every position concerned and writes nothing.
"""

import hashlib
import random
import shutil
import subprocess
import sys
from pathlib import Path

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
COMMITTED = ROOT / "test-data" / "syzygy"
BROKEN = COMMITTED / "broken"
DATE = "2026-11-30"
WITNESSES = (
    f"python-chess {chess.__version__} (chess.syzygy) and shakmaty-syzygy "
    "0.28.1 with shakmaty 0.30.3 (shakmaty-probe/)"
)

ENDGAME_EPD_SHA256 = "0c9c03315a05cdffb1cbbadc8e75f6501dcbd0c92f2751d901deb17e97030d83"
CHESS_CSV_SHA256 = "86b310d9ba2fe0de0b47df1c534633b95ed5e17f5c8f2c767f6838b3e623cc57"

COLUMNS_PUBLISHED = "id\tfen\tside\twdl\tdtz\tpublished-wdl\tpublished-dtz\tdtz-table"
COLUMNS_RANDOM = "id\tfen\tside\twdl\tdtz\tkind\tdtz-table"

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
    """Which side to move the DTZ table of the position's material holds.

    `both` for a table whose two sides have the same pieces, `this` when it
    holds the position's side to move, and `other` when it holds only the
    other side, so that a DTZ probe has to search one ply. Read from the
    table header by python-chess's own DTZ reader; it labels the row and is
    not an expected value.
    """
    table = tables.dtz[chess.syzygy.calc_key(board)]
    table.init_table_dtz()
    if table.symmetric:
        return "both"
    _, success = table._probe_dtz_table(board, 2)
    return "other" if success == -1 else "this"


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

def materials(tables, count):
    """The material keys, such as KQvKR, of the WDL tables with count pieces."""
    return sorted(key for key in tables.wdl if sum(c.isalpha() for c in key) - 1 == count)


def place(rng, material, white_first, turn, fixed=None):
    """A position with the material on random squares, or None if illegal."""
    first, second = material.split("v")
    white, black = (first, second) if white_first else (second, first)
    board = chess.Board(None)
    board.turn = turn
    occupied = dict(fixed or {})
    for square, piece in occupied.items():
        board.set_piece_at(square, piece)
    wanted = [chess.Piece.from_symbol(c.upper()) for c in white] + [
        chess.Piece.from_symbol(c.lower()) for c in black]
    for square, piece in occupied.items():
        wanted.remove(piece)
    for piece in wanted:
        squares = [s for s in chess.SQUARES if s not in occupied
                   and not (piece.piece_type == chess.PAWN and chess.square_rank(s) in (0, 7))]
        square = rng.choice(squares)
        occupied[square] = piece
        board.set_piece_at(square, piece)
    if not board.is_valid():
        return None
    return board


def random_position(rng, keys, turn):
    while True:
        board = place(rng, rng.choice(keys), rng.random() < 0.5, turn)
        if board is not None:
            return board


def terminal_position(rng, keys, turn, wanted):
    """A position whose side to move is checkmated or stalemated."""
    while True:
        board = place(rng, rng.choice(keys), rng.random() < 0.5, turn)
        if board is None:
            continue
        if wanted == "checkmate" and board.is_checkmate():
            return board
        if wanted == "stalemate" and board.is_stalemate():
            return board


def en_passant_position(rng, keys, turn):
    """A position in which the side to move can capture en passant."""
    keys = [k for k in keys if "P" in k.split("v")[0] and "P" in k.split("v")[1]]
    while True:
        file = rng.randrange(8)
        neighbour = file + rng.choice((-1, 1))
        if not 0 <= neighbour < 8:
            continue
        mover = chess.WHITE if turn else chess.BLACK
        rank = 4 if turn == chess.WHITE else 3
        pushed = chess.square(file, rank)
        capturer = chess.square(neighbour, rank)
        fixed = {
            pushed: chess.Piece(chess.PAWN, not mover),
            capturer: chess.Piece(chess.PAWN, mover),
        }
        target = chess.square(file, rank + (1 if turn == chess.WHITE else -1))
        origin = chess.square(file, rank + (2 if turn == chess.WHITE else -2))
        board = place(rng, rng.choice(keys), rng.random() < 0.5, turn, fixed)
        if board is None or board.piece_at(target) or board.piece_at(origin):
            continue
        board.ep_square = target
        if board.is_valid() and board.has_legal_en_passant():
            return board


def en_passant_matters(tables, board):
    """Whether ignoring the en passant capture changes the WDL or DTZ."""
    without = board.copy()
    without.ep_square = None
    if not without.is_valid():
        return True
    return probe_python(tables, board) != probe_python(tables, without)


def random_rows(rng, tables, count):
    keys = materials(tables, count)
    boards = []
    seen = set()

    def add(board, kind):
        fen = board.fen()
        if fen in seen:
            return False
        seen.add(fen)
        boards.append((board, kind))
        return True

    while len(boards) < RANDOM_COUNT:
        add(random_position(rng, keys, chess.WHITE if len(boards) % 2 == 0 else chess.BLACK), "random")
    for wanted in ("checkmate", "stalemate"):
        found = 0
        while found < TERMINAL_COUNT:
            turn = chess.WHITE if found % 2 == 0 else chess.BLACK
            if add(terminal_position(rng, keys, turn, wanted), wanted):
                found += 1
    if any("P" in k.split("v")[0] and "P" in k.split("v")[1] for k in keys):
        # Half of them where ignoring the capture changes the table result.
        found = mattering = 0
        while found < EN_PASSANT_COUNT:
            turn = chess.WHITE if found % 2 == 0 else chess.BLACK
            board = en_passant_position(rng, keys, turn)
            matters = en_passant_matters(tables, board)
            if mattering < EN_PASSANT_COUNT // 2 and not matters:
                continue
            if add(board, "en-passant-matters" if matters else "en-passant"):
                found += 1
                mattering += matters
    if count >= 5:
        # No table of 3 or 4 pieces gives a cursed win or a blessed loss.
        for wanted, kind in ((1, "cursed-win"), (-1, "blessed-loss")):
            found = 0
            while found < CURSED_COUNT:
                turn = chess.WHITE if found % 2 == 0 else chess.BLACK
                board = random_position(rng, keys, turn)
                if tables.probe_wdl(board) == wanted and add(board, kind):
                    found += 1
    return [{"id": f"random-{count}:{index}", "fen": board.fen(), "kind": kind}
            for index, (board, kind) in enumerate(boards, 1)]


def random_positions(probe, directories):
    tables = open_tables(directories)
    largest = max(sum(c.isalpha() for c in key) - 1 for key in tables.wdl)
    written = []
    for count in range(3, largest + 1):
        if count > 5:
            break
        rng = random.Random(SEED + count)
        rows = random_rows(rng, tables, count)
        problems = witnesses_agree(rows, tables, probe, directories)
        if problems:
            stop(problems)
        written.append((count, rows))
    header = (
        f"# Written by fisher-wkh.1 on {DATE} with syzygy.py random (seed\n"
        f"# {SEED} plus the piece count), on python-chess {chess.__version__}.\n"
        f"# wdl and dtz: {WITNESSES}, which agree on every row.\n"
        "# See README.md for the columns.\n"
    )
    for count, rows in written:
        write(HERE / f"random-{count}.tsv", header, COLUMNS_RANDOM, rows)


# Broken copies.

BROKEN_TABLE = "KRvKN.rtbw"
# Black to move and lost, with no capture for Black: the WDL probe reads
# KRvKN alone. Its block lies past the middle of the table, and python-chess
# reads the copy with the flipped byte as a draw.
BROKEN_FEN = "8/8/8/1n1R4/8/5K1k/8/8 b - - 0 1"


def block_of(tables, board):
    """The byte range of the compressed block the WDL probe of board reads."""
    seen = []
    table_class = chess.syzygy.WdlTable
    original = table_class.decompress_pairs

    def record(self, d, idx):
        seen.append((self, d, idx))
        return original(self, d, idx)

    table_class.decompress_pairs = record
    try:
        tables.probe_wdl(board)
    finally:
        table_class.decompress_pairs = original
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


def broken(probe):
    source = COMMITTED / BROKEN_TABLE
    data = source.read_bytes()
    board = chess.Board(BROKEN_FEN)
    if any(board.is_capture(move) for move in board.legal_moves):
        raise SystemExit("the broken copies' position must have no capture")
    tables = open_tables([COMMITTED])
    intact = tables.probe_wdl(board)
    block, start, end = block_of(tables, board)
    tables.close()

    # Cut one byte before that block: the size is no longer 16 more than a
    # multiple of 64, and the block the position needs is gone.
    truncated = data[: start - 1]
    if len(truncated) % 64 == 16 or len(truncated) < len(data) // 2:
        raise SystemExit("cut past the middle and off the size rule")
    bad_magic = bytes([data[0] ^ 0xFF]) + data[1:]
    flipped = bytearray(data)
    flipped[start] ^= 0xFF
    copies = {"truncated": truncated, "bad-magic": bad_magic, "flipped-byte": bytes(flipped)}

    lines = [
        f"# Written by fisher-wkh.1 on {DATE} with syzygy.py broken, from\n",
        f"# test-data/syzygy/{BROKEN_TABLE} (sha256 {sha256(source)}, {len(data)} bytes).\n",
        f"# Position probed: {BROKEN_FEN}; intact WDL {intact} (python-chess).\n",
        f"# The WDL probe of that position reads compressed block {block}, bytes\n",
        f"# {start} to {end - 1} of the table.\n",
        "case\tbytes\tsha256\tchange\tpython-chess\tshakmaty-syzygy\n",
    ]
    changes = {
        "truncated": f"the first {len(truncated)} bytes only",
        "bad-magic": "byte 0 XOR 0xFF",
        "flipped-byte": f"byte {start} XOR 0xFF, the first byte of block {block}",
    }
    for case, content in copies.items():
        directory = BROKEN / case
        if directory.exists():
            shutil.rmtree(directory)
        directory.mkdir(parents=True)
        (directory / BROKEN_TABLE).write_bytes(content)
        try:
            with chess.syzygy.open_tablebase(str(directory)) as copy:
                python = str(copy.probe_wdl(board))
        except Exception as error:  # noqa: BLE001  any failure is the answer
            python = f"{type(error).__name__}: {error}"
        result = subprocess.run(
            [str(probe), str(directory)], input=BROKEN_FEN + "\n",
            capture_output=True, text=True)
        if result.returncode == 0:
            _, wdl, _ = result.stdout.strip().split("\t")
            shakmaty = wdl
        else:
            shakmaty = f"exit {result.returncode}: {result.stderr.strip()}"
        python = python.replace(str(ROOT) + "/", "")
        lines.append(
            f"{case}\t{len(content)}\t{hashlib.sha256(content).hexdigest()}\t"
            f"{changes[case]}\t{python}\t{shakmaty}\n")
    (HERE / "broken.tsv").write_text("".join(lines))
    print("".join(lines), end="")


# The 6 and 7 piece tables the published positions need.

def needed(probe, chess_csv, five, candidates):
    """Prints the tables beyond 5 pieces that each published position needs.

    Starts each position from the committed set and the 5-piece set in
    <five> alone, probes it with both witnesses, and adds from <candidates>
    every table a witness says is missing, until both answer.
    """
    import re
    import tempfile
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
    elif command == "broken" and len(rest) == 1:
        broken(Path(rest[0]).resolve())
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
