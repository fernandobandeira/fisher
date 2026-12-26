"""Questions asked with a table that cannot be read, by a real reader and real
damaged copies. Writes unreadable.tsv.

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
COPIES = ("none", "missing KRvKN", "broken/dtz-bad-magic", "broken/wdl-bad-magic", "broken/wdl-truncated")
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
    """Keeps the position whose probe failed."""

    failed = None

    def wdl(self, board):
        try:
            return super().wdl(board)
        except model.BrokenTable as error:
            self.failed = board.fen(), str(error)
            raise


COLUMNS = ("id fen start moves-played ply remaining alpha beta tables ends error-at-move attempt unreadable-position "
           "charged answer entry-of-the-question killer-moves-at-ply earlier-positions").split()
COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by unreadable.py on python-chess 1.11.2, never from fisher.
README.md says how each copy is made and which directory comes first."""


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
        *(place if stopped else ("-", "-")), tables.failed[0] if stopped else "-", played.search.nodes, played.answer,
        "as it was" if before == after else "written", "as they were" if killers[0] == killers[1] else "credited",
        "as they were" if played.path == [*played.earlier, model.key(board)] else "changed"))))
    return found, place if stopped else None


def rows(prepared):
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
        if place:
            holds(found)
        yield found, directories


def holds(found):
    """What an error must leave, and that another reader must open the table
    there too: a reader that looks at captures first still has a quiet move."""
    board = chess.Board(found["unreadable-position"])
    kept = found["entry-of-the-question"], found["killer-moves-at-ply"], found["earlier-positions"], found["answer"]
    if kept != ("as it was", "as they were", "as they were", "none"):
        raise ValueError(f"{found['id']}: {kept}")
    if all(board.is_capture(move) for move in board.legal_moves):
        raise ValueError(f"{found['id']}: every move is a capture")


def witnessed(found, probe):
    """shakmaty-syzygy fails at the same position, and reads it with the tables whole."""
    checked = 0
    for (told, directories) in found:
        if told["ends"] != "error":
            continue
        fen = told["unreadable-position"]
        for places, fails in ((directories, True), (origin.DIRECTORIES, False)):
            ran = subprocess.run([probe, *map(str, places)], input=fen + "\n", capture_output=True, text=True, check=False)
            read = ran.returncode == 0 and "rror" not in ran.stdout + ran.stderr
            if read == fails:
                raise ValueError(f"{told['id']}, {told['tables']}: {ran.stdout}{ran.stderr}")
        checked += 1
    print(f"shakmaty-syzygy fails at the same position in {checked} of {checked} rows, and reads it with whole tables")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        prepare(folder)
        every = list(rows(folder))
        if "--witness" in sys.argv:
            witnessed(every, sys.argv[sys.argv.index("--witness") + 1])
    write(HERE, "unreadable.tsv", COLUMNS, [told for told, _ in every], COMMENT, "--check" in sys.argv)
