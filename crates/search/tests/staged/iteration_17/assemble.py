#!/usr/bin/env python3
"""Assemble and verify the literal successors in a new scratch directory."""

import argparse
import hashlib
from pathlib import Path
import subprocess

EXPECTATIONS = Path("verification/expectations")
EVIDENCE = EXPECTATIONS / "past-the-horizon/iteration-17"
ACTIVE = EVIDENCE / "active"
ROOT_SCORES = EXPECTATIONS / "past-the-horizon/root-scores.tsv"
ASPIRATION = EXPECTATIONS / "aspiration-windows"
STAGE = Path("crates/search/tests/staged/iteration_17")
BASE = "22a6ddf256010b583c322ae79f59417e979735ec"
COPIES = {
    "root-scores.tsv": ROOT_SCORES,
    "aspiration-roots.tsv": ASPIRATION / "roots.tsv",
    "aspiration-runs.tsv": ASPIRATION / "runs.tsv",
    "retained-order.tsv": STAGE / "retained-order.tsv",
}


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


def verify_copies(root, directory):
    paths = [path for _, path in manifest(root / STAGE / "data.sha256")]
    if len(paths) != len(COPIES) or set(paths) != {Path(name) for name in COPIES}:
        raise ValueError("data.sha256 must name exactly the four active files")
    if directory.is_symlink() or {path.name for path in directory.iterdir()} != set(COPIES):
        raise ValueError(f"{directory}: expected exactly the four active files")
    for name in COPIES:
        path = directory / name
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"{path}: expected a regular file")
    verify(directory, manifest(root / STAGE / "data.sha256"))
    retained = (root / COPIES["retained-order.tsv"]).read_bytes()
    if (directory / "retained-order.tsv").read_bytes() != retained:
        raise ValueError("active retained-order.tsv differs from the dormant copy")


def check_active(root, present):
    wanted = {(b"A", bytes(ACTIVE / name)) for name in COPIES} if present else set()
    arguments = ("--name-status", "-z", "--no-renames")
    staged = subprocess.check_output(
        ["git", "diff", "--cached", *arguments, BASE, "--", EXPECTATIONS],
    ).split(b"\0")
    status = set(zip(staged[0:-1:2], staged[1::2]))
    if status != wanted:
        raise ValueError(f"unexpected staged expectation changes relative to {BASE}: {sorted(status)}")
    if subprocess.check_output(["git", "diff", *arguments, "--", EXPECTATIONS]):
        raise ValueError("unstaged expectation changes")
    if subprocess.check_output(["git", "ls-files", "-z", "--others", "--exclude-standard", "--", EXPECTATIONS]):
        raise ValueError("untracked expectations")
    directory = root / ACTIVE
    if present:
        verify_copies(root, directory)
        for name in COPIES:
            path = ACTIVE / name
            match = subprocess.run(
                ["grep", "-qE", "-f", ".githooks/protected-paths"],
                input=bytes(path) + b"\n", check=False,
            )
            if match.returncode != 0:
                raise ValueError(f"{path}: missing from protected paths")
    elif directory.exists() or directory.is_symlink():
        raise ValueError(f"{directory}: expected the active directory to be absent")
    print("The expectation inventory, guards and bytes match the requested state.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group(required=True)
    options.add_argument("output", nargs="?", type=Path, help="new directory for the assembled files")
    options.add_argument("--check-active", choices=("absent", "present"), help="verify repository expectations")
    args = parser.parse_args()
    root = Path.cwd()
    if args.check_active is not None:
        check_active(root, args.check_active == "present")
        return
    output = args.output
    verify(root, manifest(root / EVIDENCE / "sources.sha256"))
    verify(root / EVIDENCE, manifest(root / EVIDENCE / "data.sha256"))
    output.mkdir()
    mapped_sources(root, output)
    amend_fields(root, output)
    amend_literals(root, output)
    amend_aspiration(root, output)
    verify(output, manifest(root / EVIDENCE / "successors.sha256"))
    active = output / ACTIVE
    active.mkdir(parents=True)
    for name, source in COPIES.items():
        tree = root if source.parent == STAGE else output
        (active / name).write_bytes((tree / source).read_bytes())
    verify_copies(root, active)
    print("The eight literal successors and four active copies match their staged digests.")


if __name__ == "__main__":
    main()
