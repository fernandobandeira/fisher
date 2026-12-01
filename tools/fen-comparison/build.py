#!/usr/bin/env python3
"""Builds the three shim test binaries and the fisher release binary of a shimmed tree,
copies them into <out>/bin, and writes <out>/binaries.json for readers.py (FUZZ_MANIFEST).

    python3 build.py <tree> <out>

Copying keeps a run's binaries fixed even if the tree is rebuilt or reverted later.
"""
import argparse
import json
import os
import shutil
import subprocess
from pathlib import Path

ENV = dict(os.environ, PATH=os.path.expanduser("~/.cargo/bin") + os.pathsep + os.environ.get("PATH", ""))


def build(tree, args, target):
    command = ["cargo", *args, "--locked", "--release", "--message-format=json"]
    completed = subprocess.run(command, cwd=tree, stdout=subprocess.PIPE, text=True, env=ENV, check=False)
    executables = []
    for line in completed.stdout.splitlines():
        event = json.loads(line)
        if event["reason"] == "compiler-message":
            print(event["message"].get("rendered") or event["message"]["message"], end="")
        if event["reason"] == "compiler-artifact" and event.get("executable") and event["target"]["name"] == target:
            executables.append(event["executable"])
    completed.check_returncode()
    if len(executables) != 1:
        raise RuntimeError(f"expected one executable for {target}, got {executables}")
    return executables[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("tree", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    tree, out = args.tree.resolve(), args.out.resolve()
    here = Path(__file__).resolve().parent
    if subprocess.run(["python3", str(here / "apply_shims.py"), str(tree), "--check"],
                      stdout=subprocess.DEVNULL).returncode != 0:
        parser.error(f"the shims are not applied in {tree}; run apply_shims.py first")
    (out / "bin").mkdir(parents=True, exist_ok=True)
    manifest = {"tree": str(tree)}
    for key, package, target in (
        ("fisher", "uci", "fuzz_shim"),
        ("checker", "uci", "session_rules"),
        ("runner", "fisher", "transcripts"),
    ):
        src = build(tree, ["test", "-p", package, "--test", target, "--no-run"], target)
        dst = out / "bin" / f"{key}-{target}"
        shutil.copy2(src, dst)
        manifest[key] = str(dst)
    src = build(tree, ["build", "-p", "fisher", "--bin", "fisher"], "fisher")
    dst = out / "bin" / "fisher"
    shutil.copy2(src, dst)
    manifest["binary"] = str(dst)
    (out / "binaries.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(json.dumps(manifest, indent=2))


if __name__ == "__main__":
    main()
