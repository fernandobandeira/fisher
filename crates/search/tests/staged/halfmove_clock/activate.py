#!/usr/bin/env python3
"""Apply or reverse the dormant D200 checks in a disposable worktree."""

import argparse
import hashlib
from pathlib import Path
import subprocess
import sys

STAGE = Path(__file__).resolve().parent
BASE = "c5d4f31058a474da9d6855a95ef2ad0bace887bd"


def git(root, *args):
    return subprocess.run(
        ["git", "-C", str(root), *args], check=True, stdout=subprocess.PIPE
    ).stdout


def manifest(path):
    entries = {}
    for row in path.read_text(encoding="utf-8").splitlines():
        digest, name = row.split("  ", 1)
        file = Path(name)
        if file.is_absolute() or ".." in file.parts or name in entries:
            raise ValueError(f"invalid manifest path: {row}")
        entries[name] = digest
    if not entries:
        raise ValueError(f"empty manifest: {path.name}")
    return entries


def verify(root, entries):
    for name, expected in entries.items():
        path = root / name
        if path.is_symlink():
            raise ValueError(f"unexpected symbolic link: {path}")
        if expected == "-":
            if path.exists():
                raise ValueError(f"expected absent path: {path}")
            continue
        actual = hashlib.sha256(path.read_bytes()).hexdigest()
        if actual != expected:
            raise ValueError(f"{path}: expected {expected}, got {actual}")


def status(root):
    return {
        row.decode() for row in git(root, "diff", "--cached", "--name-only", "-z").split(b"\0") if row
    }


def activate(root, reverse):
    verify(STAGE, manifest(STAGE / "SHA256SUMS"))
    git(root, "merge-base", "--is-ancestor", BASE, "HEAD")
    before = manifest(STAGE / "before.sha256")
    after = manifest(STAGE / "after.sha256")
    if before.keys() != after.keys():
        raise ValueError("activation and inverse name different paths")
    verify(root, manifest(STAGE / "inputs.sha256"))
    patch = STAGE / "activate.patch"
    patch_paths = set()
    for row in git(root, "apply", "--numstat", "-z", str(patch)).split(b"\0"):
        if row:
            _, _, name = row.decode().split("\t")
            patch_paths.add(name)
    if patch_paths != before.keys():
        raise ValueError("activation patch paths differ from the manifest")
    if status(root) != (patch_paths if reverse else set()):
        raise ValueError("index does not match the requested direction")
    git(root, "diff", "--quiet")
    verify(root, after if reverse else before)
    flags = ["--reverse"] if reverse else []
    git(root, "apply", "--check", "--index", "--unidiff-zero", *flags, str(patch))
    git(root, "apply", "--index", "--unidiff-zero", *flags, str(patch))
    verify(root, before if reverse else after)
    if status(root) != (set() if reverse else patch_paths):
        raise ValueError("unexpected index after activation")
    git(root, "diff", "--quiet")
    verify(root, manifest(STAGE / "inputs.sha256"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("direction", choices=["apply", "reverse"])
    parser.add_argument("worktree", type=Path)
    args = parser.parse_args()
    try:
        root = args.worktree.resolve()
        if Path(git(root, "rev-parse", "--show-toplevel").decode().strip()) != root:
            raise ValueError("give the root of the disposable worktree")
        activate(root, args.direction == "reverse")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(error, file=sys.stderr)
        return 1
    print(f"{args.direction}: verified manifest and worktree")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
