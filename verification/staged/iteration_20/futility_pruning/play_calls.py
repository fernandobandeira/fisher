#!/usr/bin/env python3
"""Check the reviewed play paths and reproduce real extra calls in an export."""

import argparse
import collections
from pathlib import Path
import re
import subprocess
import sys

from activate import PARENT, child_environment, exported, git


SEARCH = Path("crates/search/src")
LIB = SEARCH / "lib.rs"
ROOT_PROBE = SEARCH / "syzygy/root_tablebase.rs"
TOKENS = re.compile(
    r'//[^\n]*|/\*|\*/|(?:br|r)(?P<hashes>\#*)"(?s:.*?)"(?P=hashes)'
    r'|(?:b|c)?"(?:\\.|[^"\\])*"|(?:b)?\x27(?:\\.|[^\x27\\])\x27'
    r'|(?:r\#)?[A-Za-z_]\w*|::|[^\s]'
)


def lex(text):
    result = []
    comment_depth = 0
    for match in TOKENS.finditer(text):
        word = match.group()
        if word == "/*":
            comment_depth += 1
        elif word == "*/" and comment_depth:
            comment_depth -= 1
        elif not comment_depth and not word.startswith("//"):
            result.append(word.removeprefix("r#"))
    if comment_depth:
        raise ValueError("unclosed production source comment")
    return result


def sites(root, retained):
    counts = collections.Counter()
    if retained:
        paths = git(root, "ls-tree", "-r", "--name-only", PARENT, "--", str(SEARCH)).decode().splitlines()
        relative_paths = (Path(path) for path in paths)
    else:
        relative_paths = (path.relative_to(root) for path in sorted((root / SEARCH).rglob("*.rs")))
    for relative in relative_paths:
        if relative.suffix != ".rs" or relative.name == "tests.rs" or "tests" in relative.relative_to(SEARCH).parts:
            continue
        data = git(root, "show", f"{PARENT}:{relative}").decode() if retained else (root / relative).read_text()
        words = lex(data)
        for before, word in zip([""] + words, words):
            if word == "play_legal_move":
                counts[relative, word] += 1
            if word == "play" and before in (".", "::"):
                counts[relative, word] += 1
    return counts


def retained_slice(text, start, end):
    after = text.split(start, 1)[1]
    return lex(after.split(end, 1)[0])


def verify(root):
    retained = sites(root, True)
    wanted = {
        (LIB, "play_legal_move"): 2, (LIB, "play"): 1,
        (ROOT_PROBE, "play_legal_move"): 2,
    }
    if retained != wanted:
        raise ValueError(f"retained play inventory differs: {retained}")
    found = sites(root, False)
    if found != wanted:
        raise ValueError(f"production play inventory differs: {found}")

    for file, begin, end, description in [
        (LIB, "fn search_played_move(", "fn search_reached(", "limits, admission and charge"),
        (LIB, "fn play_legal_move(", "fn search_horizon(", "one legal play and its observation"),
        (ROOT_PROBE, "fn probe_moves(", "\n#[", "root tablebase ranking"),
    ]:
        staged = git(root, "show", f"{PARENT}:{file}").decode()
        current = (root / file).read_text()
        if retained_slice(staged, begin, end) != retained_slice(current, begin, end):
            raise ValueError(f"production play path differs: {description}")


def faults(root):
    exported(root)
    path = root / LIB
    retained = path.read_bytes()
    anchor = b"    before_node()?;\n    #[cfg(test)]\n    let before_node = original_before_node;"
    if retained.count(anchor) != 1:
        raise ValueError("the admitted play must have one distinct limit check")
    verify(root)
    for statement in [
        b"    let _ = play_legal_move(position, movement);\n",
        b"    let _ = position.play(movement);\n",
        b"    let _ = Position::play(position, movement);\n",
    ]:
        try:
            path.write_bytes(retained.replace(anchor, statement + anchor))
            subprocess.run(["cargo", "check", "--locked", "-p", "search", "--lib"], cwd=root, check=True, env=child_environment())
            try:
                verify(root)
            except ValueError as error:
                if not str(error).startswith("production play inventory differs: "):
                    raise
                print(f"{statement.decode().strip()} rejected by the play inventory")
            else:
                raise ValueError(f"accepted an uncharged play: {statement.decode().strip()}")
        finally:
            path.write_bytes(retained)
        verify(root)
    print("Restored the original play inventory after every fault")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--faults", action="store_true")
    args = parser.parse_args()
    root = args.root.resolve()
    if args.faults:
        faults(root)
    else:
        verify(root)
        print("The production play inventory and reviewed paths agree")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
