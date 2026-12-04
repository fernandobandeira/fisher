"""Read and compare the enclosing repository's shared config and shallow boundary."""

import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys


def git(root, *args):
    return subprocess.check_output(["git", "-C", str(root), *args])


def snapshot(common):
    config = {}
    path = common / "config"
    if path.exists():
        entries = git(common, "config", "--file", str(path), "--no-includes", "--list", "-z")
        for entry in entries.split(b"\0")[:-1]:
            key, separator, value = os.fsdecode(entry).partition("\n")
            if not re.fullmatch(r"branch\..+\.[^.]+", key, flags=re.DOTALL):
                config.setdefault(key, []).append(value if separator else None)
    try:
        shallow = sorted((common / "shallow").read_text(encoding="ascii").splitlines())
    except FileNotFoundError:
        shallow = None
    return {"common": str(common), "config": config, "shallow": shallow}


def escape_config(value):
    return (value.replace("\\", "\\\\").replace('"', '\\"')
            .replace("\n", "\\n").replace("\t", "\\t").replace("\b", "\\b"))


def repair_config(common, key, old, new):
    path = str(common / "config")
    commands = []
    if new is not None:
        commands.append(shlex.join(["git", "-C", str(common), "config", "--file", path, "--unset-all", key]))
    if old is not None:
        # Render config syntax so a valueless setting stays distinct from an
        # empty string, and the original order and multiplicity are retained.
        prefix, _, name = key.rpartition(".")
        section, dot, subsection = prefix.partition(".")
        header = f'[{section} "{escape_config(subsection)}"]' if dot else f"[{section}]"
        rows = [header, *(name if value is None else f'{name} = "{escape_config(value)}"' for value in old)]
        commands.append(shlex.join(["printf", "\\n%s\\n", *rows]) + " >> " + shlex.quote(path))
    return " && ".join(commands)


def show(values):
    return "<absent>" if values is None else json.dumps(values)


def verify(before, after, root, report):
    config_before, config_after = before["config"], after["config"]
    changed = [key for key in sorted(config_before.keys() | config_after.keys())
               if config_before.get(key) != config_after.get(key)]
    common = Path(before["common"])
    if changed:
        print("Repository shared config changed during scripts/check.", file=report)
        for key in changed[:10]:
            old, new = config_before.get(key), config_after.get(key)
            print(f"  {json.dumps(key)}: {show(old)} -> {show(new)}. "
                  f"Restore: {repair_config(common, key, old, new)}", file=report)
        if len(changed) > 10:
            print(f"  {len(changed) - 10} more changed keys.", file=report)

    shallow_before, shallow_after = before["shallow"], after["shallow"]
    shallow_changed = shallow_after is not None and shallow_after != shallow_before
    if shallow_changed:
        old = "complete" if shallow_before is None else f"shallow {shallow_before}"
        repair = shlex.join(["git", "-C", str(root), "fetch", "--unshallow", "origin"])
        print(f"Repository shallow state or boundary changed during scripts/check. "
              f"Previous state: {old}. To restore full history: {repair}", file=report)
    return bool(changed or shallow_changed)


if __name__ == "__main__":
    if sys.argv[1] == "snapshot":
        common = git(Path.cwd(), "rev-parse", "--path-format=absolute", "--git-common-dir")
        print(json.dumps(snapshot(Path(os.fsdecode(common.removesuffix(b"\n"))))))
    else:
        before = json.load(sys.stdin)
        sys.exit(verify(before, snapshot(Path(before["common"])), Path.cwd(), sys.stderr))
