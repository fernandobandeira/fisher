#!/usr/bin/env python3
"""Apply or reverse the dormant Syzygy verifier in a disposable checkout."""

import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import sys

BASE = "79253639f43c0d1089207c89e8e7c4e43159c49e"
STAGE = Path(__file__).resolve().parent


def git(root, *args):
    return subprocess.run(
        ["git", "-C", str(root), *args], check=True, stdout=subprocess.PIPE
    ).stdout


def manifest(file):
    entries = {}
    for line in file.read_text(encoding="utf-8").splitlines():
        digest, name = line.split("  ", 1)
        path = Path(name)
        if (
            path.is_absolute() or ".." in path.parts or name in entries
            or not re.fullmatch(r"-|[a-f0-9]{64}", digest)
        ):
            raise ValueError(f"invalid manifest entry in {file.name}: {line}")
        entries[name] = digest
    if not entries:
        raise ValueError(f"empty manifest: {file.name}")
    return entries


def verify(root, entries):
    for name, expected in entries.items():
        file = root / name
        if file.is_symlink():
            raise ValueError(f"unexpected symbolic link: {name}")
        if expected == "-":
            if file.exists():
                raise ValueError(f"expected absent file: {name}")
        elif hashlib.sha256(file.read_bytes()).hexdigest() != expected:
            raise ValueError(f"unexpected bytes: {name}")


def staged_paths(root):
    paths = git(root, "diff", "--cached", "--name-only", "-z")
    return {path.decode() for path in paths.split(b"\0") if path}


def activate(root, reverse):
    if Path(git(root, "rev-parse", "--show-toplevel").decode().strip()) != root:
        raise ValueError("give the root of the disposable checkout")
    git(root, "merge-base", "--is-ancestor", BASE, "HEAD")
    verify(STAGE, manifest(STAGE / "SHA256SUMS"))
    inputs = manifest(STAGE / "inputs.sha256")
    verify(root, inputs)
    before = manifest(STAGE / "before.sha256")
    after = manifest(STAGE / "after.sha256")
    if before.keys() != after.keys():
        raise ValueError("activation and reversal list different paths")
    if set(before).intersection(inputs):
        raise ValueError("the activation patch would touch a pinned input")

    patch = str(STAGE / "activate.patch")
    paths = {
        line.decode().split("\t", 2)[2]
        for line in git(root, "apply", "--numstat", "-z", patch).split(b"\0")
        if line
    }
    if paths != before.keys():
        raise ValueError("activation paths differ from the manifest")
    if staged_paths(root) != (paths if reverse else set()):
        raise ValueError("index does not match the requested direction")
    git(root, "diff", "--quiet")
    if git(root, "ls-files", "--others", "--exclude-standard", "-z"):
        raise ValueError("the disposable checkout has untracked files")
    verify(root, after if reverse else before)

    flags = ["--reverse"] if reverse else []
    git(root, "apply", "--check", "--index", "--unidiff-zero", *flags, patch)
    git(root, "apply", "--index", "--unidiff-zero", *flags, patch)
    verify(root, before if reverse else after)
    verify(root, inputs)
    if staged_paths(root) != (set() if reverse else paths):
        raise ValueError("wrong staged paths after applying the patch")
    git(root, "diff", "--quiet")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("direction", choices=["apply", "reverse"])
    parser.add_argument("checkout", type=Path)
    args = parser.parse_args()
    try:
        activate(args.checkout.resolve(), args.direction == "reverse")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(error, file=sys.stderr)
        return 1
    print(f"{args.direction}: verified manifest and checkout")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
