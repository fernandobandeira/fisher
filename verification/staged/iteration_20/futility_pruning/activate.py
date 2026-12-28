#!/usr/bin/env python3
"""Copy the reviewed tests into a disposable Git export, or reverse that copy."""

import argparse
import collections
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


BUNDLE = Path("verification/staged/iteration_20/futility_pruning")
VALUES = Path("verification/expectations")
FUTILITY = VALUES / "iteration-20/futility-pruning"
PARENT = "0cc69ebdaa881b673c4df18caf71506a84c72dec"
CRATES = "70011b0160f955b0705dec94c1d79edf9768aee8"
STAGE = "tests/staged/iteration_20_futility"
MARKER = b"#![cfg(test)]\n"
ACTIVE = {
    "search": ("late_move_reduction.rs", "null_move_trial.rs"),
    "deepening": ("limited_delivery.rs", "search_mode.rs"),
    "fisher": (),
}
SOURCES = {
    "search": ("futility_pruning.rs", "late_move_reduction.rs", "null_move_trial.rs"),
    "deepening": ("limited_delivery.rs", "search_mode.rs"),
    "fisher": ("transcripts.rs",),
}
WIRING = {
    "crates/search/src/tests.rs",
    "crates/search/tests/iteration_18_sources.rs",
    "crates/search/tests/iteration_19_sources.rs",
    "crates/deepening/tests/iteration_18_sources.rs",
    "crates/deepening/tests/iteration_19_sources.rs",
    "crates/fisher/tests/support/scripted_transcripts.rs",
    "crates/fisher/tests/iteration_20_sources.rs",
}
TABLES = {
    "iteration-18/nodes.tsv": (24, ("search",)),
    "iteration-19/effects.tsv": (166, ("search",)),
    "iteration-19/moves.tsv": (676, ("search",)),
    "iteration-19/stops.tsv": (51, ("search",)),
    "iteration-19/unreadable.tsv": (34, ("search",)),
    "iteration-19/delivery.tsv": (20, ("search", "deepening", "fisher")),
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def git(root, *arguments, data=None, env=None):
    return subprocess.run(
        ["git", "-C", str(root), *arguments],
        input=data, stdout=subprocess.PIPE, check=True, env=env,
    ).stdout


def regular(path):
    require(path.is_file() and not path.is_symlink(), f"expected a regular file: {path}")
    return path.read_bytes()


def checksum(root, names):
    return b"".join(
        f"{hashlib.sha256(regular(root / name)).hexdigest()}  {name}\n".encode()
        for name in sorted(names)
    )


def manifest(root, name):
    entries = {}
    for line in regular(root / name).decode().splitlines():
        digest, path = line.split("  ", 1)
        key = Path(path)
        require(re.fullmatch("[0-9a-f]{64}", digest) and not key.is_absolute()
                and ".." not in key.parts and path not in entries, f"invalid manifest entry: {line}")
        entries[path] = digest
    require(entries, f"empty manifest: {name}")
    require(checksum(root, entries) == regular(root / name), f"changed input: {name}")
    return entries


def table(data):
    lines = data.decode().splitlines(keepends=True)
    header = next(i for i, line in enumerate(lines) if not line.startswith("#"))
    columns = lines[header].rstrip("\n").split("\t")
    require(len(set(columns)) == len(columns), "duplicate table columns")
    return lines, header, columns


def cells(data):
    lines, header, columns = table(data)
    for line in lines[header + 1:]:
        row = line.rstrip("\n").split("\t")
        require(len(row) == len(columns), "wrong row width")
        yield dict(zip(columns, row))


def row_id(file, row):
    if file.endswith("/moves.tsv"):
        return f"{row['id']} {row['place']} {row['move']}"
    if file.endswith("/stops.tsv"):
        return f"{row['id']} {row['refused-play']}"
    if file.endswith("/unreadable.tsv"):
        return f"{row['id']} {row['tables']}"
    if file.endswith("/delivery.tsv"):
        return row["name"]
    if file.endswith("/nodes.tsv"):
        return f"{row['id']} {row['node-limit']}"
    return row["id"]


def successors(root, bundle):
    retained = {name: table(regular(root / VALUES / name)) for name in TABLES}
    changes = collections.defaultdict(dict)
    for item in cells(regular(root / FUTILITY / "successors.tsv")):
        file = item["file"]
        lines, header, columns = retained[file]
        index = int(item["line"]) - 1
        require(header < index < len(lines), f"invalid retained row: {item}")
        fields = lines[index].rstrip("\n").split("\t")
        require(len(fields) == len(columns), f"wrong retained row width: {item}")
        row = dict(zip(columns, fields))
        require(row_id(file, row) == item["row"], f"wrong row identity: {item}")
        field = item["field"]
        require(row[field] == item["retained"] != item["successor"], f"wrong retained cell: {item}")
        selected = changes[file, index]
        require(field not in selected, f"repeated cell: {item}")
        selected[field] = item["successor"]
    require(sum(map(len, changes.values())) == 1280, "expected 1,280 successor cells")
    count = collections.Counter(file for file, _ in changes)
    require(count == {file: spec[0] for file, spec in TABLES.items()}, "wrong successor row counts")
    audit = list(cells(regular(bundle / "audit-rows.tsv")))
    keys = {(row["table"], int(row["line"]) - 1): row["successor-fields"] for row in audit}
    require(len(audit) == len(keys) == 971, "expected 971 distinct audited rows")
    require(keys == {key: ",".join(sorted(fields)) for key, fields in changes.items()},
            "the audited rows and successor field assignments differ")
    for (file, index), changed in changes.items():
        lines, _, columns = retained[file]
        values = lines[index].rstrip("\n").split("\t")
        for field, value in changed.items():
            values[columns.index(field)] = value
        lines[index] = "\t".join(values) + "\n"
    for file, (lines, header, columns) in retained.items():
        if file.endswith("/nodes.tsv"):
            new, new_header, new_columns = table(regular(root / FUTILITY / "nodes.tsv"))
            require(columns == new_columns and len(new) - new_header - 1 == 48, "wrong new node rows")
            require(len(lines) - header - 1 == 42, "wrong retained node rows")
            lines.extend(new[new_header + 1:])
        data = "".join(lines).encode()
        for crate in TABLES[file][1]:
            yield f"crates/{crate}/{STAGE}/{Path(file).name}", data


def exported(root):
    require((root / ".git").is_dir() and (root / ".git/futility-export").is_file(),
            "the activation runs in an export made by this script")
    parent = regular(root / ".git/futility-export").decode().strip()
    require(git(root, "rev-parse", "HEAD").decode().strip() == parent, "export head changed")
    require(git(root, "rev-parse", "HEAD:crates").decode().strip() == CRATES, "wrong crates tree")
    return parent


def export(source, destination, revision):
    require(not destination.exists(), "export destination must be new")
    parent = git(source, "rev-parse", f"{revision}^{{commit}}").decode().strip()
    require(git(source, "merge-base", "--is-ancestor", PARENT, parent) == b"", "wrong ancestry")
    require(git(source, "rev-parse", f"{parent}:crates").decode().strip() == CRATES, "wrong crates tree")
    bundle = source / BUNDLE
    manifest(bundle, "sources.sha256")
    destination.mkdir()
    git(destination, "init", "-q")
    objects = git(source, "rev-parse", "--path-format=absolute", "--git-path", "objects").decode().strip()
    (destination / ".git/objects/info/alternates").write_text(objects + "\n")
    git(destination, "update-ref", "--no-deref", "HEAD", parent)
    git(destination, "read-tree", parent)
    git(destination, "checkout-index", "--all")
    git(destination, "config", "core.hooksPath", ".githooks")
    if not (destination / BUNDLE).exists():
        shutil.copytree(bundle, destination / BUNDLE)
    else:
        require(snapshot(destination / BUNDLE) == snapshot(bundle), "bundle differs from the export")
    (destination / ".git/futility-export").write_text(parent + "\n")
    print(f"Exported {parent} to {destination}")


def snapshot(root):
    return {
        str(path.relative_to(root)): (path.stat().st_mode, hashlib.sha256(regular(path)).digest())
        for path in root.rglob("*") if path.is_file() or path.is_symlink()
    }


def inventory(root):
    with tempfile.TemporaryDirectory(dir=root / ".git") as private:
        env = {**os.environ, "GIT_INDEX_FILE": str(Path(private) / "index")}
        git(root, "read-tree", "HEAD", env=env)
        git(root, "add", "-A", env=env)
        tree = git(root, "write-tree", env=env).decode().strip()
    return tree


def patch_paths(bundle):
    patch = regular(bundle / "activate.patch").decode()
    paths = [line.removeprefix("+++ b/") for line in patch.splitlines() if line.startswith("+++ b/")]
    require(len(paths) == len(WIRING) and set(paths) == WIRING, "wrong patch destinations")
    return paths


def approved(root, bundle):
    checked = manifest(bundle, "sources.sha256")
    require({"activate.patch", "activate.py", "audit-rows.tsv"} <= checked.keys(),
            "missing activation inputs")
    values = root / FUTILITY
    # The historical manifests use their original order. Verify them as written.
    for source, file in ((values, "SHA256SUMS"), (root, FUTILITY / "sources.sha256")):
        subprocess.run(["shasum", "-a", "256", "-c", str(file)],
                       cwd=source, stdout=subprocess.DEVNULL, check=True)
    existing = {f"crates/{crate}/src/tests/{name}" for crate, files in ACTIVE.items() for name in files}
    existing.update(patch_paths(bundle))
    copies = dict(successors(root, bundle))
    for crate, active in ACTIVE.items():
        wanted = set(SOURCES[crate])
        present = {entry.name for entry in (bundle / crate).iterdir()}
        require(present == wanted, f"wrong dormant copies for {crate}")
        for name in sorted(wanted):
            require(f"{crate}/{name}" in checked, f"missing source digest: {crate}/{name}")
            source = bundle / crate / name
            dormant = regular(source)
            copies[f"crates/{crate}/{STAGE}/{name}"] = dormant
            if crate == "fisher":
                destination = "crates/fisher/tests/support/futility_pruning_transcripts.rs"
            else:
                destination = f"crates/{crate}/src/tests/{name}"
            copies[destination] = MARKER + dormant
            if name not in active:
                require(destination not in existing, f"new path marked as existing: {destination}")
    return existing, copies


def paths_changed(root, left, right):
    return set(git(root, "diff-tree", "-r", "--no-commit-id", "--name-only", "-z", left, right)
               .decode().strip("\0").split("\0")) - {""}


def export_paths(root):
    paths = []
    for directory, subdirectories, files in os.walk(root):
        where = Path(directory)
        if where == root:
            subdirectories.remove(".git")
        paths.extend(str((where / name).relative_to(root)) for name in subdirectories + files)
    return sorted(paths)


def activate(root, reverse):
    parent = exported(root)
    bundle = root / BUNDLE
    existing, copies = approved(root, bundle)
    isolated = set(copies) | existing
    for key in isolated:
        require(not root.joinpath(key).is_symlink(), f"symbolic link: {key}")
    require(not git(root, "ls-files", "--others", "--ignored", "--exclude-standard", "-z"),
            "ignored paths exist in the disposable export; build outside it")
    before = inventory(root)
    saved = root / ".git/futility-trees"
    saved_paths = root / ".git/futility-paths"
    arguments = ["apply", "--whitespace=error-all"]
    if reverse:
        original, activated = regular(saved).decode().splitlines()
        require(before == activated, "activated export differs from the recorded tree")
        git(root, *arguments, "--check", "--reverse", str(bundle / "activate.patch"))
        git(root, *arguments, "--reverse", str(bundle / "activate.patch"))
        for key in copies:
            path = root / key
            if key in existing:
                path.write_bytes(git(root, "show", f"{parent}:{key}"))
            else:
                path.unlink()
        for crate in ACTIVE:
            (root / f"crates/{crate}/{STAGE}").rmdir()
        restored = inventory(root)
        require(restored == original, "inverse does not restore the original tree")
        require(export_paths(root) == json.loads(regular(saved_paths)), "extra or missing paths after inverse")
        print(f"Inverse tree {restored}")
        saved.unlink()
        saved_paths.unlink()
        return
    require(not saved.exists() and not saved_paths.exists(), "this export has been activated")
    original_paths = export_paths(root)
    require(all(Path(name).is_relative_to(BUNDLE) for name in paths_changed(root, parent, before)),
            "original export differs outside the dormant bundle")
    for key in copies.keys() - existing:
        require(not (root / key).exists(), f"copy destination already exists: {key}")
    git(root, *arguments, "--check", str(bundle / "activate.patch"))
    git(root, *arguments, str(bundle / "activate.patch"))
    for key, data in copies.items():
        path = root / key
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    after = inventory(root)
    require(paths_changed(root, before, after) == isolated, "unapproved activation path or ignored copy")
    for crate in ACTIVE:
        for source in (bundle / crate).glob("*.rs"):
            copied = f"crates/{crate}/{STAGE}/{source.name}"
            blob = git(root, "hash-object", str(source)).strip()
            require(git(root, "rev-parse", f"{after}:{copied}").strip() == blob, f"wrong blob: {copied}")
    saved.write_text(f"{before}\n{after}\n")
    saved_paths.write_text(json.dumps(original_paths) + "\n")
    print(f"Parent {parent}\nBefore tree {before}\nActivation tree {after}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    create = sub.add_parser("export")
    create.add_argument("destination", type=Path)
    create.add_argument("--parent", default=PARENT)
    for name in ("activate", "reverse"):
        sub.add_parser(name).add_argument("destination", type=Path)
    args = parser.parse_args()
    destination = args.destination.resolve()
    if args.command == "export":
        export(Path(__file__).resolve().parents[len(BUNDLE.parts)], destination, args.parent)
    else:
        activate(destination, args.command == "reverse")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
