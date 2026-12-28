"""Counts every selection of coverage.tsv.

    python3 coverage.py

A selection is a table and conditions on its columns, `*` and `?` as in a file
name. A table with a folder is one of ../../'s, any other is one of this folder.
A line of successors.tsv is a cell, so there the rows counted are those it changes.
"""

from fnmatch import fnmatchcase
import sys

from futility import HERE, RETAINED
from tables import rows


def selected(selection):
    name, *conditions = selection.split()
    found = rows((RETAINED.parent if "/" in name else HERE) / name)
    for condition in conditions:
        field, _, pattern = condition.partition("=")
        found = [row for row in found if fnmatchcase(row[field], pattern)]
    return len({(row["file"], row["line"]) for row in found}) if name == "successors.tsv" else len(found)


if __name__ == "__main__":
    wrong = []
    for row in rows(HERE / "coverage.tsv"):
        for selection, count in ((row["retained"], row["rows"]), (row["now-shown-by"], row["rows-now"])):
            if selection.startswith("none:") and count == "-":
                continue
            got = selected(selection)
            if not got or str(got) != count:
                wrong.append(f"{row['item']}: {selection} selects {got}, not {count}")
    if wrong:
        sys.exit("\n".join(wrong))
    print(f"{len(rows(HERE / 'coverage.tsv'))} rows of the map, every selection as counted")
