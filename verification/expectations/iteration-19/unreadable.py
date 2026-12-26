"""Questions asked with a table that cannot be read, by a real reader and real
damaged copies. Writes unreadable.tsv, and unreadable-witness.tsv with --witness.

A reader opens a table only when a probe needs it. A capture that wins answers
without it, so a damaged table can stay closed for a whole question. Each row
here is what python-chess met, not where the set of pieces first appeared. A
table that is missing is no error (D139): the probe has no answer, and the
search goes on.

    python3 unreadable.py [--check] [--witness SHAKMATY_PROBE]
"""

from pathlib import Path
import subprocess
import sys
import tempfile

import chess

import model
import origin
import questions
from model import HERE
from play import Played
from tables import write

BROKEN = origin.FIXTURES / "broken"
PREPARED = "prepared KRBvKR"
MISSING = {"missing KRvKN": "KRvKN", "missing KRBvKR": "KRBvKR"}
HEALTHY, TRUNCATED = "broken/dtz-bad-magic", "broken/wdl-truncated"
COPIES = ("none", "missing KRvKN", HEALTHY, "broken/wdl-bad-magic", TRUNCATED)
DAMAGED = COPIES[3:]

# id, position, beta, R, and what each damaged table does: the move and the
# attempt its error falls in, or "" where nothing opens it. By hand.
CASES = (
    ("full-attempt-meets-the-error", "4n3/8/1n6/3Pk3/2B5/RK3n2/8/8 w - - 0 1", (), -44, 6, ("b3b4", "full")),
    ("shorter-attempt-meets-the-error", "6b1/8/4R2B/5P2/8/5kn1/8/6Kn w - - 0 1", (), 167, 7, ("e6e8", "shorter")),
)


def cases():
    """(question, copy, the error's place) for every row."""
    for name, start, moves, beta, remaining, place in CASES:
        question = questions.Question(name, "", start, moves=moves, beta=beta, remaining=remaining, tables=True)
        for asked, (move, attempt) in ((question, place),
                                       (questions.mirrored(question), (questions.turned(place[0]), place[1]))):
            for copy in COPIES:
                yield asked, copy, (move, attempt) if copy in DAMAGED else None
    # Rook takes knight wins at once wherever these reach KRvKN, so nothing opens it.
    for name, start, entered, beta, move, _ in origin.cases():
        if name.startswith("blessed-loss-knight"):
            question = questions.Question(name, "", start, moves=(entered,), beta=beta, remaining=origin.REMAINING,
                                          tables=True)
            for copy in COPIES:
                yield question, copy, None
            yield question, "missing KRBvKR", None
            yield question, PREPARED, PREPARED


def prepare(folder):
    """KRBvKR.rtbw with byte 0 XOR 0xFF, as broken/wdl-bad-magic/ has it for KRvKN,
    and a directory for each missing table, with every other table in it."""
    for name, table in MISSING.items():
        (Path(folder) / name).mkdir()
        for directory in origin.DIRECTORIES:
            for file in directory.glob("*.rtb?"):
                if file.stem != table:
                    (Path(folder) / name / file.name).symlink_to(file.resolve())
    damaged = bytearray((origin.FIXTURES / "cursed-win/KRBvKR.rtbw").read_bytes())
    damaged[0] ^= 0xFF
    (Path(folder) / PREPARED).mkdir()
    (Path(folder) / PREPARED / "KRBvKR.rtbw").write_bytes(damaged)


class Reader(model.Tables):
    """Keeps the position whose probe failed, and which file could not be read."""

    failed = None

    def wdl(self, board):
        try:
            return super().wdl(board)
        except model.BrokenTable as error:
            file = str(error.__cause__).split("'")[1]
            self.failed = board.fen(), f"{Path(file).name}: {error}"
            raise


COLUMNS = ("id fen start moves-played ply remaining alpha beta tables ends error-at-move attempt unreadable-position "
           "reader-error charged answer entry-of-the-question killer-moves-at-ply earlier-positions "
           "again-with-whole-tables").split()
COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by unreadable.py on python-chess 1.11.2, never from fisher.
README.md says how each copy is made and which directory comes first."""


def damaged_table(copy):
    return "KRBvKR" if copy == PREPARED else "KRvKN"


def asked_again(played):
    """The answer to the same question with whole tables and the memory that the
    error left. An error that left something behind could change it."""
    question = played.question
    search = model.Search(played.memory, tables=model.Tables(*origin.DIRECTORIES),
                          killer_plies=question.ply + question.remaining + 1)
    value, _ = model.direct(search, played.board, question.ply, question.remaining, question.beta - 1, question.beta,
                            played.earlier)
    return "at least" if value.score >= question.beta else "below"


def row(question, copy, tables):
    played = Played(question, tables)
    board, last = played.board, played.watch.moves[-1]
    place = (last["move"].uci(), "full" if last["why"] else "shorter" if last["reduced"] else "only")
    stopped = played.stopped == "BrokenTable"
    before, after = played.before.table.get(board), played.memory.table.get(board)
    killers = played.before.killers.get(question.ply), played.memory.killers.get(question.ply)
    found = dict(zip(COLUMNS, map(str, (
        question.id, board.fen(), chess.Board(question.start).fen(), " ".join(question.moves) or "-", question.ply,
        question.remaining, question.beta - 1, question.beta, copy, "error" if stopped else "finishes",
        *(place if stopped else ("-", "-")), *(tables.failed if stopped else ("-", "-")), played.search.nodes, played.answer,
        "as it was" if before == after else "written", "as they were" if killers[0] == killers[1] else "credited",
        "as they were" if played.path == [*played.earlier, model.key(board)] else "changed",
        asked_again(played) if stopped else "-"))))
    return found, place if stopped else None


def rows(prepared):
    healthy = {}
    for question, copy, wanted in cases():
        directories = [*origin.DIRECTORIES]
        if copy in MISSING:
            directories = [Path(prepared) / copy]
        elif copy != "none":
            directories.append(Path(prepared) / copy if copy == PREPARED else origin.FIXTURES / copy)
        tables = Reader(*directories)
        found, place = row(question, copy, tables)
        if copy == PREPARED:
            wanted = ("h3f2", "shorter") if question.id.endswith("mirrored") else ("h6f7", "shorter")
        if place != wanted:
            raise ValueError(f"{question.id}, {copy}: the error is at {place}, not {wanted}")
        if copy == "none":
            healthy[question.id] = found["answer"]
        if place:
            holds(found, copy)
            if found["again-with-whole-tables"] != healthy[question.id]:
                raise ValueError(f"{question.id}, {copy}: asked again it is {found['again-with-whole-tables']}")
        yield found, directories


def holds(found, copy):
    """Which file the reader could not read, what an error must leave, and that another reader must open the table
    there too: a reader that looks at captures first still has a quiet move."""
    board = chess.Board(found["unreadable-position"])
    kept = found["entry-of-the-question"], found["killer-moves-at-ply"], found["earlier-positions"], found["answer"]
    file = damaged_table(copy) + ".rtbw: invalid "
    if found["reader-error"] != file + ("file size" if copy == TRUNCATED else "magic header"):
        raise ValueError(f"{found['id']}, {copy}: the reader says {found['reader-error']}")
    if kept != ("as it was", "as they were", "as they were", "none"):
        raise ValueError(f"{found['id']}: {kept}")
    if all(board.is_capture(move) for move in board.legal_moves):
        raise ValueError(f"{found['id']}: every move is a capture")


WITNESS = "asked tables position wdl-field dtz-field whole-wdl whole-dtz".split()
READ_BY = """\
Read for fisher-d4k.3.1 on 2026-12-26 by ../syzygy/shakmaty-probe (shakmaty-syzygy, the version in its Cargo.lock).
unreadable.py --witness writes it. README.md says what each kind of row shows."""
REFUSED = 'Error: Custom { kind: InvalidData, error: "unexpected file size" }\n'


def told_by(probe, directories, *positions):
    """What the second reader prints for these positions, each as its three
    fields. Only a run that ends well, and echoes each position, tells anything."""
    ran = subprocess.run([probe, *map(str, directories)], input="".join(fen + "\n" for fen in positions),
                         capture_output=True, text=True, check=False)
    fields = [line.split("\t") for line in ran.stdout.splitlines()]
    if ran.returncode or ran.stderr or [each[0] for each in fields] != list(positions) or any(
            len(each) != 3 for each in fields):
        raise ValueError(f"the second reader tells nothing: {ran.returncode}, {ran.stdout!r}, {ran.stderr!r}")
    return [each[1:] for each in fields]


def refuses_to_open(probe, directories):
    """Whether the second reader refuses a table before it is asked anything."""
    ran = subprocess.run([probe, *map(str, directories)], input="", capture_output=True, text=True, check=False)
    if (ran.returncode, ran.stdout, ran.stderr) == (1, "", REFUSED):
        return True
    if (ran.returncode, ran.stdout, ran.stderr) == (0, "", ""):
        return False
    raise ValueError(f"the second reader opens the tables in no known way: {ran}")


def witnessed(found, probe):
    """What shakmaty-syzygy does with the damaged table of every row that ends in
    an error. It opens a file with a bad magic number and fails at the position,
    in the WDL field. It refuses the truncated file with its directory, so it is
    no witness of the position there."""
    if refuses_to_open(probe, origin.DIRECTORIES):
        raise ValueError("the second reader refuses the whole tables")
    refused = {}
    for told, directories in found:
        if told["ends"] != "error":
            continue
        copy, fen = told["tables"], told["unreadable-position"]
        table = damaged_table(copy)
        whole = told_by(probe, origin.DIRECTORIES, fen)[0]
        if whole[0] != str(model.Tables(*origin.DIRECTORIES).wdl(chess.Board(fen))) or not whole[1].lstrip("-").isdigit():
            raise ValueError(f"{told['id']}: the second reader reads {whole} in the whole tables")
        if refuses_to_open(probe, directories):
            refused[copy] = dict(zip(WITNESS, ("nothing", copy, "-", REFUSED.split('"')[1], "-", "-", "-")))
            continue
        wdl, dtz = told_by(probe, directories, fen)[0]
        if not wdl.startswith(f"error failed to probe wdl table {table}: "):
            raise ValueError(f"{told['id']}, {copy}: the second reader's WDL field is {wdl}")
        yield dict(zip(WITNESS, ("the position", copy, fen, wdl, dtz, *whole)))
        if table == "KRvKN":
            control = told_by(probe, [*origin.DIRECTORIES, origin.FIXTURES / HEALTHY], fen)[0]
            if control[0] != whole[0]:
                raise ValueError(f"{told['id']}, {HEALTHY}: the second reader's WDL field is {control[0]}")
            yield dict(zip(WITNESS, ("the position", HEALTHY, fen, *control, *whole)))
    if list(refused) != [TRUNCATED]:
        raise ValueError(f"the second reader refuses {list(refused)}")
    # It is the WDL file: with the whole one in its place the directory opens.
    with tempfile.TemporaryDirectory() as folder:
        (Path(folder) / "KRvKN.rtbz").symlink_to((origin.FIXTURES / TRUNCATED / "KRvKN.rtbz").resolve())
        for file, refuses in ((origin.FIXTURES / TRUNCATED, True), (origin.FIXTURES, False)):
            (Path(folder) / "KRvKN.rtbw").unlink(missing_ok=True)
            (Path(folder) / "KRvKN.rtbw").symlink_to((file / "KRvKN.rtbw").resolve())
            if refuses_to_open(probe, [folder]) != refuses:
                raise ValueError("another file than the truncated one decides whether the directory opens")
    yield from refused.values()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        prepare(folder)
        every = list(rows(folder))
        if "--witness" in sys.argv:
            read = list(witnessed(every, sys.argv[sys.argv.index("--witness") + 1]))
            write(HERE, "unreadable-witness.tsv", WITNESS, read, READ_BY, "--check" in sys.argv)
    write(HERE, "unreadable.tsv", COLUMNS, [told for told, _ in every], COMMENT, "--check" in sys.argv)
