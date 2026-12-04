"""Read and compare the enclosing repository's shared config and shallow boundary."""

import base64
import json
import os
from pathlib import Path
import re
import shlex
import stat
import subprocess
import sys
import tempfile


def config_file(path):
    try:
        mode = path.lstat().st_mode
    except FileNotFoundError:
        return "missing", None, None
    if stat.S_ISREG(mode):
        kind = "regular file"
    elif stat.S_ISLNK(mode):
        kind = "symlink"
    else:
        types = {"d": "directory", "p": "FIFO", "s": "socket", "b": "block device", "c": "character device"}
        return types.get(stat.filemode(mode)[0], "other file type"), None, None

    # A replacement or symlink target can be a pipe. Never wait on it.
    try:
        descriptor = os.open(path, os.O_RDONLY | os.O_NONBLOCK)
        try:
            if stat.S_ISREG(os.fstat(descriptor).st_mode):
                with os.fdopen(descriptor, "rb", closefd=False) as stream:
                    return kind, stream.read(), None
        finally:
            os.close(descriptor)
    except FileNotFoundError:
        pass
    except OSError as error:
        return kind, None, str(error)
    return kind, None, None

def snapshot(common):
    path = common / "config"
    config = {}
    raw = None
    config_error = None
    try:
        kind, raw, config_error = config_file(path)
    except OSError as error:
        kind = "unreadable"
        config_error = str(error)
    if raw is not None:
        # Parse the same bytes we keep for a backup, without following includes.
        result = subprocess.run(
            ["git", "-C", str(common), "config", "--file", "-", "--no-includes", "--list", "-z"],
            input=raw, capture_output=True,
        )
        if result.returncode:
            config_error = os.fsdecode(result.stderr).strip()
        else:
            for entry in result.stdout.split(b"\0")[:-1]:
                key, separator, value = os.fsdecode(entry).partition("\n")
                if not re.fullmatch(r"branch\..+\.[^.]+", key, flags=re.DOTALL):
                    config.setdefault(key, []).append(value if separator else None)
    try:
        shallow = sorted((common / "shallow").read_text(encoding="ascii").splitlines())
    except FileNotFoundError:
        shallow = None
    return {"common": str(common), "config": config, "config_kind": kind, "config_error": config_error,
            "raw": base64.b64encode(raw).decode("ascii") if raw is not None else None, "shallow": shallow}


def save_config(before, root):
    common = Path(before["common"])
    result = subprocess.run(
        ["git", "-C", str(root), "worktree", "list", "--porcelain", "-z"],
        capture_output=True,
    )
    if result.returncode:
        raise OSError("could not list the repository's worktrees")
    worktrees = [Path(os.fsdecode(field.removeprefix(b"worktree ")))
                 for field in result.stdout.split(b"\0") if field.startswith(b"worktree ")]
    if not worktrees:
        raise OSError("Git did not report any repository worktrees")
    main, *linked = worktrees
    # Keep the main checkout protected even if Git now considers it bare.
    main_paths = (main, common.parent) if common.name == ".git" else (main,)
    excluded = [path.resolve() for path in (root, common, *main_paths, *linked)]
    candidates = [os.environ.get(key) for key in ("TMPDIR", "TEMP", "TMP")] + ["/tmp", "/var/tmp"]
    for candidate in filter(None, candidates):
        directory = Path(candidate).resolve()
        if any(directory.is_relative_to(repo) for repo in excluded):
            continue
        try:
            descriptor, name = tempfile.mkstemp(prefix="fisher-config-before-", dir=directory)
        except OSError:
            continue
        try:
            with os.fdopen(descriptor, "wb") as stream:
                stream.write(base64.b64decode(before["raw"]))
        except OSError:
            Path(name).unlink()
            raise
        return name
    raise OSError("no writable temporary directory outside the repository")

def show(values):
    return shlex.quote(json.dumps(values))


def verify(before, after, root, report):
    config_before, config_after = before["config"], after["config"]
    error = after["config_error"]
    changed = [] if error else [key for key in sorted(config_before.keys() | config_after.keys())
                                if config_before.get(key) != config_after.get(key)]
    kind_changed = before["config_kind"] != after["config_kind"]
    config_changed = bool(changed or kind_changed or error)
    if config_changed:
        print("Repository shared config changed during scripts/check.", file=report)
        if kind_changed:
            print(f'  Config path type: {before["config_kind"]} is now {after["config_kind"]}.', file=report)
        if error:
            print(f"  Could not read current config: {json.dumps(error)}", file=report)
        for key in changed[:10]:
            old, new = config_before.get(key), config_after.get(key)
            label = show(key)
            if old is None:
                line = f"added: {label} is {show(new)}"
            elif new is None:
                line = f"removed: {label} was {show(old)}"
            else:
                line = f"changed: {label} was {show(old)} now {show(new)}"
            print(f"  {line}", file=report)
        if len(changed) > 10:
            print(f"  {len(changed) - 10} more changed keys.", file=report)
        if before["raw"] is not None:
            try:
                saved = save_config(before, root)
            except OSError as save_error:
                print(f"  Could not save the original config: {json.dumps(str(save_error))}", file=report)
            else:
                print(f"  Original config saved at {json.dumps(saved)}.", file=report)
                print("  The owner restores settings by comparing the original and current config files by hand.", file=report)
        else:
            print("  No original config bytes were available to save.", file=report)

    shallow_before, shallow_after = before["shallow"], after["shallow"]
    shallow_changed = shallow_after is not None and shallow_after != shallow_before
    if shallow_changed:
        old = "complete" if shallow_before is None else f"shallow {shallow_before}"
        print(f"Repository shallow state or boundary changed during scripts/check. Previous state: {old}. "
              "Make the history complete again by fetching with --unshallow from the remote it came from.", file=report)
    return config_changed or shallow_changed


def main():
    if sys.argv[1] == "snapshot":
        result = subprocess.run(
            ["git", "-C", str(Path.cwd()), "rev-parse", "--path-format=absolute", "--git-common-dir"],
            capture_output=True,
        )
        if result.returncode:
            print("scripts/check requires a Git repository.", file=sys.stderr)
            return 1
        state = snapshot(Path(os.fsdecode(result.stdout.removesuffix(b"\n"))))
        if state["config_error"]:
            print(f'Cannot read the starting shared config: {json.dumps(state["config_error"])}', file=sys.stderr)
            return 1
        print(json.dumps(state))
        return 0
    before = json.load(sys.stdin)
    return verify(before, snapshot(Path(before["common"])), Path.cwd(), sys.stderr)


if __name__ == "__main__":
    sys.exit(main())
