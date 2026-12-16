"""Build and copy the readers, and write the binary paths to a manifest."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess


ROOT = Path(__file__).resolve().parents[3]


def executable(args, target):
    command = ["cargo", *args, "--locked", "--release", "--message-format=json"]
    completed = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, text=True)
    paths = []
    for line in completed.stdout.splitlines():
        event = json.loads(line)
        if event["reason"] == "compiler-message":
            message = event["message"]
            print(message.get("rendered") or message["message"], end="")
        if (event["reason"] == "compiler-artifact" and event.get("executable")
                and event["target"]["name"] == target):
            paths.append(Path(event["executable"]))
    completed.check_returncode()
    if len(paths) != 1:
        raise RuntimeError(f"expected one executable for {target}, got {paths}")
    return paths[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="directory for the manifest and reader binaries")
    out = parser.parse_args().out.resolve()
    out.mkdir(parents=True, exist_ok=True)

    manifest = {}
    for name, target, args in (
        ("binary", "fisher", ["build", "-p", "fisher", "--bin", "fisher"]),
        ("runner", "transcripts", ["test", "-p", "fisher", "--test", "transcripts", "--no-run"]),
        ("checker", "session_rules", ["test", "-p", "uci", "--test", "session_rules", "--no-run"]),
    ):
        source = executable(args, target)
        destination = out / f"{name}{source.suffix}"
        shutil.copy2(source, destination)
        manifest[name] = str(destination)

    path = out / "binaries.json"
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(path)


if __name__ == "__main__":
    main()
