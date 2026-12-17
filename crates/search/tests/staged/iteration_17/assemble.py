#!/usr/bin/env python3
"""Assemble and verify the literal successors in a new scratch directory."""

import argparse
import hashlib
from pathlib import Path

EXPECTATIONS = Path("verification/expectations")
EVIDENCE = EXPECTATIONS / "past-the-horizon/iteration-17"
ROOT_SCORES = EXPECTATIONS / "past-the-horizon/root-scores.tsv"
ASPIRATION = EXPECTATIONS / "aspiration-windows"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def manifest(path):
    for row in path.read_text().splitlines():
        expected, name = row.split("  ", 1)
        yield expected, Path(name)


def verify(root, entries):
    for expected, path in entries:
        actual = digest(root / path)
        if actual != expected:
            raise ValueError(f"{path}: expected {expected}, found {actual}")


def rows(root, name):
    for line in (root / EVIDENCE / name).read_bytes().splitlines():
        if line and not line.startswith(b"#"):
            yield line.split(b"\t")


def mapped_sources(root, output):
    for _, path in manifest(root / EVIDENCE / "successors.sha256"):
        destination = output / path
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes((root / path).read_bytes())


def amend_fields(root, output):
    path = output / ROOT_SCORES
    lines = path.read_bytes().split(b"\n")
    for line, column, before, after in rows(root, "root-fields.tsv"):
        index = int(line) - 1
        field = int(column) - 1
        cells = lines[index].split(b"\t")
        if cells[field] != before:
            raise ValueError(f"{ROOT_SCORES}:{index + 1}:{field + 1}: old value differs")
        cells[field] = after
        lines[index] = b"\t".join(cells)
    path.write_bytes(b"\n".join(lines))


def amend_literals(root, output):
    for name, line, before, after in rows(root, "literals.tsv"):
        path = output / name.decode("ascii")
        lines = path.read_bytes().split(b"\n")
        index = int(line) - 1
        if lines[index].count(before) != 1:
            raise ValueError(f"{name.decode()}:{index + 1}: expected one original literal")
        lines[index] = lines[index].replace(before, after, 1)
        path.write_bytes(b"\n".join(lines))


def amend_aspiration(root, output):
    for name in ("roots", "runs"):
        path = output / ASPIRATION / f"{name}.tsv"
        lines = path.read_bytes().split(b"\n")
        for number, *record in rows(root, f"aspiration-{name}.tsv"):
            lines[int(number) - 1] = b"\t".join(record)
        tie = (root / EVIDENCE / f"tie-{name}.tsv").read_bytes().splitlines()
        if name == "runs":
            lines.insert(47, tie.pop(0))
        lines[-1:-1] = tie
        path.write_bytes(b"\n".join(lines))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory for the assembled files")
    output = parser.parse_args().output
    root = Path.cwd()
    verify(root, manifest(root / EVIDENCE / "sources.sha256"))
    verify(root / EVIDENCE, manifest(root / EVIDENCE / "data.sha256"))
    output.mkdir()
    mapped_sources(root, output)
    amend_fields(root, output)
    amend_literals(root, output)
    amend_aspiration(root, output)
    verify(output, manifest(root / EVIDENCE / "successors.sha256"))
    print("The literal successors match all eight staged SHA-256 digests.")


if __name__ == "__main__":
    main()
