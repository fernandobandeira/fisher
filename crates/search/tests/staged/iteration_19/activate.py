"""Activate, check or reverse the iteration 19 verifier on a scratch export."""

import argparse
from collections import Counter
import hashlib
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]
STAGED = Path("crates/search/tests/staged/iteration_19")
MARKER = b"#![cfg(test)]\n"
COPIES = {
    "crates/search/src/tests/late_move_reduction.rs": (STAGED / "search.rs", MARKER),
    "crates/search/src/tests/late_move_reduction_receiving.rs": (STAGED / "receiving.rs", MARKER),
    "crates/search/tests/iteration_19_sources.rs": (STAGED / "source_check.rs", b""),
    "crates/deepening/src/tests/limited_delivery.rs": (
        Path("crates/deepening/tests/staged/iteration_19/delivery.rs"), MARKER
    ),
    "crates/deepening/tests/iteration_19_sources.rs": (
        Path("crates/deepening/tests/staged/iteration_19/source_check.rs"), b""
    ),
    # The transcript is registered directly at its staged path.
}
TRANSCRIPT = Path("crates/fisher/tests/staged/iteration_19/transcripts.rs")
SEARCH_LIBRARY = "crates/search/src/lib.rs"
REGISTRATIONS = (
    SEARCH_LIBRARY,
    "crates/search/src/history.rs",
    "crates/search/src/move_order.rs",
    "crates/search/src/tests.rs",
    "crates/deepening/src/tests.rs",
    "crates/fisher/tests/support/scripted_transcripts.rs",
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def inventory(name, wanted):
    entries = {}
    for row in (HERE / name).read_text().splitlines():
        if row and not row.startswith("#"):
            digest, path = row.split("  ", 1)
            require(path not in entries, f"duplicate digest for {path}")
            entries[path] = digest
    require(entries.keys() == {str(path) for path in wanted}, f"{name}: missing or extra path")
    return entries


def check_digests(label, entries):
    for relative, sha in entries.items():
        path = ROOT / relative
        actual = hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else "-"
        require(actual == sha, f"{label}: {relative}: expected {sha}, found {actual}")


def check_bytes(manifest, expected):
    check_digests(manifest, inventory(manifest, expected))


def check_staged():
    staged = {path for path, _ in COPIES.values()} | {TRANSCRIPT}
    found = {
        path.relative_to(ROOT)
        for parent in {path.parent for path in staged}
        for path in (ROOT / parent).rglob("*.rs")
    }
    require(found == staged, f"staged sources differ: missing {staged - found}, extra {found - staged}")
    check_bytes("staged.sha256", staged)


def check_copies(active):
    wanted = set(COPIES) if active else set()
    found = {
        str(path.relative_to(ROOT))
        for parent in {Path(path).parent for path in COPIES}
        for pattern in ("iteration_19*.rs", "late_move_reduction*.rs", "limited_delivery*.rs")
        for path in (ROOT / parent).glob(pattern)
    }
    require(found == wanted, f"active sources differ: missing {wanted - found}, extra {found - wanted}")
    if active:
        for target, (source, marker) in COPIES.items():
            require(
                (ROOT / target).read_bytes() == marker + (ROOT / source).read_bytes(),
                f"{target}: byte drift from {source}",
            )


def check_live(active):
    check_copies(active)
    check_bytes("after.sha256" if active else "before.sha256", (*REGISTRATIONS, *COPIES))


def check_trial(search_sha256):
    require(re.fullmatch(r"[0-9a-f]{64}", search_sha256), "expected a lowercase trial search SHA-256")
    check_staged()
    check_copies(True)
    entries = inventory("after.sha256", (*REGISTRATIONS, *COPIES))
    del entries[SEARCH_LIBRARY]
    check_digests("after.sha256", entries)
    check_digests("trial search SHA-256", {SEARCH_LIBRARY: search_sha256})


def patch(*args):
    subprocess.run(
        ["git", "apply", *args, str(HERE / "activate.patch")], cwd=ROOT, check=True
    )


def activate():
    check_staged()
    check_live(False)
    patch("--check")
    patch()
    for target, (source, marker) in COPIES.items():
        with (ROOT / target).open("xb") as active:
            active.write(marker)
            active.write((ROOT / source).read_bytes())
    check_live(True)


def reverse():
    check_staged()
    check_live(True)
    patch("--reverse", "--check")
    patch("--reverse")
    for target in COPIES:
        (ROOT / target).unlink()
    check_live(False)


def test_list(path):
    lines = Counter(line for line in path.read_text().splitlines() if line.endswith(": test"))
    require(lines, f"missing compiled tests in {path}")
    return lines


def compare_lists(before, active, reversed_list):
    before, active, reversed_list = map(test_list, (before, active, reversed_list))
    require(
        before == reversed_list,
        f"inverse changed tests: lost {before - reversed_list}, extra {reversed_list - before}",
    )
    additions = test_list(HERE / "test-names.txt")
    expected = before + additions
    lost = before - active
    missing = expected - active
    extra = active - expected
    require(not lost and not missing and not extra,
            f"compiled tests differ: lost {lost}, missing {missing}, extra {extra}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("activate", "check", "reverse", "dormant", "test-lists"))
    parser.add_argument("lists", nargs="*", type=Path)
    args = parser.parse_args()
    if args.action == "test-lists":
        require(len(args.lists) == 3, "supply the before, active and reversed test lists")
        compare_lists(*args.lists)
    else:
        require(not args.lists, "test lists apply only to test-lists")
        if args.action == "activate":
            activate()
        elif args.action == "reverse":
            reverse()
        else:
            check_staged()
            check_live(args.action == "check")
    print(f"{args.action}: verified")


if __name__ == "__main__":
    main()
