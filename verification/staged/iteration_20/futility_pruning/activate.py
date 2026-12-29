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
import stat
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
DERIVED_TABLES = "derived_tables.rs"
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
    "crates/search/tests/iteration_20_tables.rs",
    "crates/deepening/tests/iteration_20_tables.rs",
    "crates/fisher/tests/iteration_20_tables.rs",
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


def child_environment():
    return {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}


def git(root, *arguments, index=None):
    env = child_environment()
    if index is not None:
        env["GIT_INDEX_FILE"] = str(index)
    return subprocess.run(
        ["git", "-C", str(root), *arguments],
        stdout=subprocess.PIPE, check=True, env=env,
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
    metadata = root / ".git"
    require(metadata.is_dir() and not metadata.is_symlink()
            and (metadata / "futility-export").is_file(),
            "the activation runs in an export made by this script")
    parent = regular(root / ".git/futility-export").decode().strip()
    require(git(root, "rev-parse", "HEAD").decode().strip() == parent, "export head changed")
    require(git(root, "rev-parse", "HEAD:crates").decode().strip() == CRATES, "wrong crates tree")
    return parent


def export(source, destination, revision):
    require(not destination.exists() and not destination.is_symlink(), "export destination must be new")
    parent = git(source, "rev-parse", f"{revision}^{{commit}}").decode().strip()
    require(git(source, "merge-base", "--is-ancestor", PARENT, parent) == b"", "wrong ancestry")
    require(git(source, "rev-parse", f"{parent}:crates").decode().strip() == CRATES, "wrong crates tree")
    bundle = source / BUNDLE
    manifest(bundle, "sources.sha256")
    objects = git(source, "rev-parse", "--path-format=absolute", "--git-path", "objects").decode().strip()
    require(Path(objects).is_dir(), "source objects are missing")
    destination.mkdir()
    git(destination, "init", "-q")
    (destination / ".git/objects/info/alternates").write_text(objects + "\n")
    git(destination, "update-ref", "--no-deref", "HEAD", parent)
    git(destination, "read-tree", parent)
    git(destination, "checkout-index", "--all")
    git(destination, "config", "core.hooksPath", ".githooks")
    if not (destination / BUNDLE).exists():
        shutil.copytree(bundle, destination / BUNDLE)
    else:
        require(snapshot(destination / BUNDLE) == snapshot(bundle), "bundle differs from the export")
    write_snapshot(destination / ".git/futility-original", export_snapshot(destination))
    (destination / ".git/futility-export").write_text(parent + "\n")
    print(f"Exported {parent} to {destination}")


def snapshot(root):
    return {
        str(path.relative_to(root)): (path.stat().st_mode, hashlib.sha256(regular(path)).digest())
        for path in root.rglob("*") if path.is_file() or path.is_symlink()
    }


def inventory(root):
    with tempfile.TemporaryDirectory(dir=root / ".git") as private:
        index = Path(private) / "index"
        git(root, "read-tree", "HEAD", index=index)
        git(root, "add", "-A", index=index)
        tree = git(root, "write-tree", index=index).decode().strip()
    return tree


def patch_paths(bundle):
    patch = regular(bundle / "activate.patch").decode()
    paths = [line.removeprefix("+++ b/") for line in patch.splitlines() if line.startswith("+++ b/")]
    require(len(paths) == len(WIRING) and set(paths) == WIRING, "wrong patch destinations")
    return paths


def approved(root, bundle):
    checked = manifest(bundle, "sources.sha256")
    require({"activate.patch", "activate.py", "audit-rows.tsv", DERIVED_TABLES} <= checked.keys(),
            "missing activation inputs")
    values = root / FUTILITY
    # The historical manifests use their original order. Verify them as written.
    for source, file in ((values, "SHA256SUMS"), (root, FUTILITY / "sources.sha256")):
        subprocess.run(["shasum", "-a", "256", "-c", str(file)],
                       cwd=source, stdout=subprocess.DEVNULL, check=True, env=child_environment())
    existing = {f"crates/{crate}/src/tests/{name}" for crate, files in ACTIVE.items() for name in files}
    existing.update(patch_paths(bundle))
    copies = dict(successors(root, bundle))
    table_check = regular(bundle / DERIVED_TABLES)
    for crate, active in ACTIVE.items():
        copies[f"crates/{crate}/{STAGE}/{DERIVED_TABLES}"] = table_check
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


def export_snapshot(root, *, include_git=False):
    """Record directory names, symlinks, file bytes and modes without following links."""
    result = {}
    for directory, subdirectories, files in os.walk(root):
        where = Path(directory)
        if where == root and not include_git:
            subdirectories.remove(".git")
        for name in subdirectories + files:
            path = where / name
            mode = path.lstat().st_mode
            if stat.S_ISLNK(mode):
                content = os.readlink(path)
            elif stat.S_ISREG(mode):
                content = hashlib.sha256(regular(path)).hexdigest()
            else:
                require(stat.S_ISDIR(mode), f"unsupported path in export: {path}")
                content = None
            result[str(path.relative_to(root))] = [mode, content]
    return result


def write_snapshot(path, evidence):
    path.write_text(json.dumps(evidence, sort_keys=True) + "\n")


def compare_snapshot(root, expected, context):
    current = export_snapshot(root)
    extra = current.keys() - expected.keys()
    missing = expected.keys() - current.keys()
    changed = {name for name in current.keys() & expected.keys() if current[name] != expected[name]}
    require(not (extra or missing or changed),
            f"{context}: extra {sorted(extra)}, missing {sorted(missing)}, changed {sorted(changed)}")


def activate(root, reverse):
    parent = exported(root)
    bundle = root / BUNDLE
    saved = root / ".git/futility-trees"
    active_snapshot = root / ".git/futility-activated"
    original = json.loads(regular(root / ".git/futility-original"))
    if reverse:
        previous_tree, activated = regular(saved).decode().splitlines()
        compare_snapshot(root, json.loads(regular(active_snapshot)), "activated export differs")
    else:
        require(not saved.exists() and not active_snapshot.exists(), "this export has been activated")
        compare_snapshot(root, original, "original export differs")

    existing, copies = approved(root, bundle)
    isolated = set(copies) | existing
    require(not git(root, "ls-files", "--others", "--ignored", "--exclude-standard", "-z"),
            "ignored paths exist in the disposable export; build outside it")
    patch = str(bundle / "activate.patch")
    arguments = ["apply", "--whitespace=error-all"]
    if reverse:
        git(root, *arguments, "--check", "--reverse", patch)
        git(root, *arguments, "--reverse", patch)
        for key in copies:
            path = root / key
            if key in existing:
                path.write_bytes(git(root, "show", f"{parent}:{key}"))
            else:
                path.unlink()
        for crate in ACTIVE:
            (root / f"crates/{crate}/{STAGE}").rmdir()
        restored = inventory(root)
        require(restored == previous_tree, "inverse does not restore the original tree")
        compare_snapshot(root, original, "inverse differs from the original export")
        print(f"Inverse tree {restored}")
        saved.unlink()
        active_snapshot.unlink()
        return
    for crate in ACTIVE:
        require(f"crates/{crate}/{STAGE}" not in original,
                f"staging directory already exists: {crate}")
    for key in copies.keys() - existing:
        require(key not in original, f"copy destination already exists: {key}")
    require(not git(root, "--no-optional-locks", "diff", "--name-only", "-z",
                    parent, "--", ".", f":(exclude){BUNDLE}"),
            "original export differs outside the dormant bundle")
    git(root, *arguments, "--check", patch)

    before = inventory(root)
    git(root, *arguments, patch)
    for key, data in copies.items():
        path = root / key
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    after = inventory(root)
    require(paths_changed(root, before, after) == isolated, "unapproved activation path or ignored copy")
    for crate in ACTIVE:
        sources = [*(bundle / crate).glob("*.rs"), bundle / DERIVED_TABLES]
        for source in sources:
            copied = f"crates/{crate}/{STAGE}/{source.name}"
            blob = git(root, "hash-object", str(source)).strip()
            require(git(root, "rev-parse", f"{after}:{copied}").strip() == blob, f"wrong blob: {copied}")
    write_snapshot(active_snapshot, export_snapshot(root))
    saved.write_text(f"{before}\n{after}\n")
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
    if args.command == "export":
        export(Path(__file__).resolve().parents[len(BUNDLE.parts)], args.destination.absolute(), args.parent)
    else:
        activate(args.destination.resolve(), args.command == "reverse")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
