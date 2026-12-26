"""Reads and writes the staged tables of this directory."""

import sys


def rows(path):
    lines = [line.rstrip("\n") for line in open(path, encoding="utf-8") if line.strip() and not line.startswith("#")]
    names = lines[0].split("\t")
    return [dict(zip(names, line.split("\t"), strict=True)) for line in lines[1:]]


def write(folder, name, columns, found, comment, check):
    """Writes a table, or compares it byte for byte with the one that is there."""
    text = "".join(f"# {line}\n" for line in comment.split("\n")) + "\t".join(columns) + "\n"
    text += "".join("\t".join(row[column] for column in columns) + "\n" for row in found)
    path = folder / name
    if check:
        if path.read_text(encoding="utf-8") != text:
            sys.exit(f"{name} is not what the derivation gives")
        print(f"{name}: {len(found)} rows, the same bytes")
    else:
        path.write_text(text, encoding="utf-8")
        print(f"{name}: {len(found)} rows written")
