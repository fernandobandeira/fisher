#!/usr/bin/env python3
"""Apply or reverse one phase of the dormant verifier in a disposable worktree."""

import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import sys

BASE = "e2c3631be53924d6d840782f1d83fa1b24915719"
HERE = Path(__file__).resolve().parent
PHASES = ("replay", "wiring", "trial")


def git(root, *args):
    return subprocess.run(
        ["git", "-C", str(root), *args], stdout=subprocess.PIPE, check=True
    ).stdout


def manifest(file, *, absent=False):
    result = {}
    for line in file.read_text(encoding="utf-8").splitlines():
        digest, name = line.split("  ", 1)
        path = Path(name)
        if (
            path.is_absolute() or ".." in path.parts or name in result
            or not (re.fullmatch(r"[0-9a-f]{64}", digest) or (absent and digest == "-"))
        ):
            raise ValueError(f"{file.name}: invalid entry {line}")
        result[name] = digest
    if not result:
        raise ValueError(f"{file.name}: empty manifest")
    return result


def verify(root, entries):
    for name, expected in entries.items():
        path = root / name
        if root not in path.resolve().parents or path.is_symlink():
            raise ValueError(f"unexpected symbolic link: {name}")
        if expected == "-":
            if path.exists():
                raise ValueError(f"expected no file: {name}")
            continue
        actual = hashlib.sha256(path.read_bytes()).hexdigest()
        if actual != expected:
            raise ValueError(f"unexpected bytes: {name}")


def matches(root, entries):
    try:
        verify(root, entries)
    except (ValueError, OSError):
        return False
    return True


def names(data):
    return {name.decode() for name in data.split(b"\0") if name}


def apply(root, phase, reverse):
    if Path(git(root, "rev-parse", "--show-toplevel").decode().strip()).resolve() != root:
        raise ValueError("give the root of the disposable worktree")
    git(root, "merge-base", "--is-ancestor", BASE, "HEAD")
    git(root, "diff", "--quiet")
    if names(git(root, "ls-files", "--others", "--exclude-standard", "-z")):
        raise ValueError("untracked files in the disposable worktree")

    verify(root, manifest(HERE / "SHA256SUMS"))
    inputs = manifest(HERE / "inputs.sha256")
    verify(root, inputs)
    before = manifest(HERE / f"{phase}.before.sha256", absent=phase == "trial")
    after = manifest(HERE / f"{phase}.after.sha256")
    if before.keys() != after.keys() or before.keys() & inputs.keys():
        raise ValueError("activation must preserve every pinned input")

    previous = {}
    for prior in PHASES[:PHASES.index(phase)]:
        previous.update(manifest(HERE / f"{prior}.after.sha256"))
    later = PHASES[PHASES.index(phase) + 1:]
    if any(matches(root, manifest(HERE / f"{name}.after.sha256")) for name in later):
        raise ValueError("reverse the later phase first")
    untouched = {name: digest for name, digest in previous.items() if name not in before}
    verify(root, untouched)

    permitted = previous.keys() | (before.keys() if reverse else set())
    staged = names(git(root, "diff", "--cached", "--name-only", "-z"))
    if staged - permitted:
        raise ValueError(f"index contains paths outside the requested phase: {sorted(staged - permitted)}")
    patch = str(HERE / f"{phase}.patch")
    patch_paths = {
        line.decode().split("\t", 2)[2]
        for line in git(root, "apply", "--numstat", "-z", patch).split(b"\0")
        if line
    }
    if patch_paths != before.keys():
        raise ValueError("patch paths differ from the manifest")
    verify(root, after if reverse else before)
    options = ["--reverse"] if reverse else []
    git(root, "apply", "--index", "--unidiff-zero", "--check", *options, patch)
    git(root, "apply", "--index", "--unidiff-zero", *options, patch)
    verify(root, before if reverse else after)
    verify(root, untouched)
    verify(root, inputs)
    git(root, "diff", "--quiet")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("direction", choices=("apply", "reverse"))
    parser.add_argument("phase", choices=PHASES)
    parser.add_argument("worktree", type=Path)
    args = parser.parse_args()
    try:
        apply(args.worktree.resolve(), args.phase, args.direction == "reverse")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(error, file=sys.stderr)
        return 1
    print(f"{args.direction} {args.phase}: verified worktree and manifests")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
