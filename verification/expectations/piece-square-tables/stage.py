"""Write and check the files of verification/expectations/piece-square-tables/.

Written on 2026-12-05 by fisher-b2e.2, by an author who implements none of
fisher-b2e.4, on python-chess 1.11.2 and Python 3.9.6. Run from this
directory:

    python3 -I stage.py tables        # pesto.tsv, transcribed from pesto.c
    python3 -I stage.py evaluations   # evaluations.tsv, by pesto.py
    python3 -I stage.py check         # all three files agree with their sources
    python3 -I stage.py broken        # each broken copy of pesto.py fails

`tables` reads the numbers of pesto.c with a regular expression and writes
them in the layout of pesto.tsv; nothing is typed by hand. `check` writes
nothing: it fails unless pesto.tsv is what `tables` writes, evaluations.tsv is
what `evaluations` writes, and pesto.py gives every value of counted.tsv,
which was counted by hand (README.md, "Counted by hand"). `broken` runs each
broken copy of pesto.py (pesto.FAULTS) over the staged values and prints how
many it gets wrong; each must get at least one wrong.
"""

from pathlib import Path
import re
import sys

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))  # -I leaves the script's directory off sys.path
ROOT = HERE.parents[2]
SOURCES = (
    ("ordering-sample", ROOT / "strength/records/ordering-sample.tsv"),
    ("series-openings", ROOT / "strength/positions/series-openings.epd"),
)
KIND_ORDER = ("pawn", "knight", "bishop", "rook", "queen", "king")
PHASE_OF = {"mg": "opening", "eg": "endgame"}

TABLES_HEADER = """\
# PeSTO's piece values, piece-square tables and phase weights (fisher-b2e.2).
#
# Source: the code block of https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function
# ("Source Code"), fetched on 2026-12-05 (UTC) from the wiki's read-only
# recovery, which shows no revision number; kept unchanged in pesto.c, whose
# header gives the block's SHA-256. Values by Ronald Friederich (RofChade);
# code based on Pawel Koziol's PeSTO version of TSCP by Tom Kerrigan.
# Licence: CC BY-SA 3.0 (https://creativecommons.org/licenses/by-sa/3.0/), as
# the whole wiki; this file is an adaptation of the published code and is
# under the same licence. Changes: the numbers are laid out as records below.
#
# Written by `python3 -I stage.py tables`, which reads every number from
# pesto.c; `python3 -I stage.py check` fails if this file differs from it.
# README.md in this directory says how PeSTO computes the evaluation from
# these numbers, with the lines of pesto.c.
#
# Records, fields split at tabs:
#   value <phase> <piece kind> <centipawns>     mg_value / eg_value, pesto.c 54-55
#   table <phase> <piece kind> <rank> <8 entries, files a to h>
#                                               the 12 *_table arrays, pesto.c 60-190
#   weight <piece kind> <phase weight>          gamephaseInc, pesto.c 212
#   maximum <game phase>                        the cap and divisor 24, pesto.c 254-256
# <phase> is opening (PeSTO's mg) or endgame (PeSTO's eg). <rank> is the rank
# whose entry a White piece reads; the tables are laid out from a8, as
# published, so rank 8 comes first. A Black piece reads the entry of its
# square mirrored from rank to rank (pesto.c 51 and 223-224).
"""


def transcribe(source):
    """The records of pesto.tsv from the text of pesto.c."""
    lines = []
    for prefix in ("mg", "eg"):
        found = re.search(rf"int {prefix}_value\[6\] = \{{([^}}]*)\}};", source)
        numbers = [int(n) for n in re.findall(r"-?\d+", found.group(1))]
        assert len(numbers) == 6
        for kind, number in zip(KIND_ORDER, numbers):
            lines.append(f"value\t{PHASE_OF[prefix]}\t{kind}\t{number}")
    for prefix in ("mg", "eg"):
        for kind in KIND_ORDER:
            found = re.search(rf"int {prefix}_{kind}_table\[64\] = \{{([^}}]*)\}};", source)
            numbers = [int(n) for n in re.findall(r"-?\d+", found.group(1))]
            assert len(numbers) == 64
            for row in range(8):
                entries = "\t".join(str(n) for n in numbers[8 * row: 8 * row + 8])
                lines.append(f"table\t{PHASE_OF[prefix]}\t{kind}\t{8 - row}\t{entries}")
    found = re.search(r"int gamephaseInc\[12\] = \{([^}]*)\};", source)
    increments = [int(n) for n in re.findall(r"-?\d+", found.group(1))]
    assert len(increments) == 12
    for index, kind in enumerate(KIND_ORDER):
        # Indexed by 2 * kind + color (pesto.c 32-43): both colors weigh the same.
        assert increments[2 * index] == increments[2 * index + 1]
        lines.append(f"weight\t{kind}\t{increments[2 * index]}")
    assert "if (mgPhase > 24) mgPhase = 24;" in source
    assert "int egPhase = 24 - mgPhase;" in source
    assert "return (mgScore * mgPhase + egScore * egPhase) / 24;" in source
    lines.append("maximum\t24")
    return TABLES_HEADER + "\n".join(lines) + "\n"


def staged_positions():
    """(source, line number, FEN) for every position nobody picked."""
    for name, path in SOURCES:
        for number, line in enumerate(path.read_text().splitlines(), start=1):
            if not line or line.startswith("#"):
                continue
            yield name, number, line.split("\t")[0]


EVALUATIONS_HEADER = """\
# PeSTO's evaluation of positions nobody picked (fisher-b2e.2).
#
# Written on 2026-12-05 by `python3 -I stage.py evaluations` in this directory,
# with python-chess 1.11.2 on Python 3.9.6, by an author who implements none of
# fisher-b2e.4. The evaluation is pesto.py's: PeSTO's tables (pesto.tsv), for
# the side to move, in centipawns. Nothing here came from fisher.
#
# Positions: every row of strength/records/ordering-sample.tsv (300, drawn from games
# by the seed in its header) and every line of strength/positions/series-openings.epd
# (2,000), in file order.
#
# Columns, split at tabs: source file (ordering-sample or series-openings),
# line number in it, FEN, evaluation.
"""


def evaluations_text():
    import pesto

    rows = []
    for name, number, fen in staged_positions():
        rows.append(f"{name}\t{number}\t{fen}\t{pesto.evaluate(chess.Board(fen))}")
    return EVALUATIONS_HEADER + "\n".join(rows) + "\n"


def staged_values():
    """(label, FEN, evaluation) from evaluations.tsv and counted.tsv."""
    for path in (HERE / "evaluations.tsv", HERE / "counted.tsv"):
        for line in path.read_text().splitlines():
            if not line or line.startswith("#"):
                continue
            fields = line.split("\t")
            if path.name == "counted.tsv":
                yield fields[0], fields[1], int(fields[2])
            else:
                yield f"{fields[0]}:{fields[1]}", fields[2], int(fields[3])


def check():
    import pesto

    failures = []
    if (HERE / "pesto.tsv").read_text() != transcribe((HERE / "pesto.c").read_text()):
        failures.append("pesto.tsv differs from what `stage.py tables` writes from pesto.c")
    if (HERE / "evaluations.tsv").read_text() != evaluations_text():
        failures.append("evaluations.tsv differs from what `stage.py evaluations` writes")
    counted = 0
    for label, fen, expected in staged_values():
        actual = pesto.evaluate(chess.Board(fen))
        if actual != expected:
            failures.append(f"{label}: {fen}: staged {expected}, pesto.py {actual}")
        counted += 1
    for failure in failures:
        print(failure)
    print(f"{counted} staged values checked; {len(failures)} failures")
    return not failures


def broken():
    import pesto

    values = list(staged_values())
    caught = True
    for fault, meaning in pesto.FAULTS.items():
        wrong = [label for label, fen, expected in values
                 if pesto.evaluate(chess.Board(fen), fault) != expected]
        hand = [label for label in wrong if ":" not in label]
        print(f"{fault} ({meaning}): {len(wrong)} of {len(values)} wrong; "
              f"counted by hand: {', '.join(hand) or 'none'}")
        caught = caught and bool(wrong)
    return caught


COMMANDS = ("tables", "evaluations", "check", "broken")


def main():
    # Exactly one known command and nothing else, before any file is written.
    if len(sys.argv) != 2 or sys.argv[1] not in COMMANDS:
        sys.exit(f"usage: python3 -I stage.py {{{'|'.join(COMMANDS)}}}; got {sys.argv[1:]!r}")
    command = sys.argv[1]
    if command == "tables":
        (HERE / "pesto.tsv").write_text(transcribe((HERE / "pesto.c").read_text()))
    elif command == "evaluations":
        (HERE / "evaluations.tsv").write_text(evaluations_text())
    elif command == "check":
        sys.exit(0 if check() else 1)
    else:
        sys.exit(0 if broken() else 1)


if __name__ == "__main__":
    main()
