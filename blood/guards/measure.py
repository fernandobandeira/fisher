"""Measure each package with its own tests in a temporary copy."""

from collections import Counter
from dataclasses import dataclass
import shutil
from time import perf_counter

from run import ALLOWED, ROOT, Blood, CheckFailure, elapsed, executed_tests, failure_details, require, test_package
from source import is_test_file, lex, line_number, walk_sources

MARKER = "fisher-blood-function-entry-"


@dataclass(frozen=True)
class Function:
    name: str
    opening: int
    body: list


def closing(tokens, opening):
    opener = tokens[opening].text
    closer = {"(": ")", "{": "}"}[opener]
    depth = 1
    for index in range(opening + 1, len(tokens)):
        token = tokens[index].text
        depth += (token == opener) - (token == closer)
        if depth == 0:
            return index
    return None


def functions(source):
    """Find named fn bodies. Contracts and declaration-only bodies are omitted."""
    tokens = list(lex(source))
    index = 0
    while index + 2 < len(tokens):
        start = index
        index += 1
        if tokens[start].text != "fn" or tokens[index].kind != "id":
            continue
        name = tokens[index].text
        index += 1
        while index + 1 < len(tokens) and tokens[index].text == "." and tokens[index + 1].kind == "id":
            name += "." + tokens[index + 1].text
            index += 2
        if index < len(tokens) and tokens[index].text == "<":
            while index < len(tokens) and tokens[index].text not in ("(", "{", "fn", "test"):
                index += 1
        if index >= len(tokens) or tokens[index].text != "(":
            continue
        end = closing(tokens, index)
        if end is None:
            continue

        index = end + 1
        while index < len(tokens):
            text = tokens[index].text
            if text in {"fn", "test", "namespace", "pub", "priv", "}", ";", "requires", "ensures"}:
                break
            if text != "{":
                index += 1
                continue
            body_end = closing(tokens, index)
            if body_end is None:
                break
            if tokens[index - 1].text in {"needs", "fails", "from"}:
                # These braced clauses are part of the signature.
                index = body_end + 1
                continue
            yield Function(name, tokens[index].end, tokens[index + 1:body_end])
            index = body_end + 1
            break
        # Revisit the next definition when scanning a declaration without a body.
        index = max(index, start + 1)


def package_functions(root, owner):
    for path in walk_sources(root / owner):
        if path.name == "package.blood" or is_test_file(path):
            continue
        source = path.read_text()
        for function in functions(source):
            yield path, source, function


def coverage(blood, owner, original_tests, limit=3):
    entries = list(package_functions(blood.cwd, owner))
    picked = entries[:limit] if limit else entries
    observed = 0
    for index, (path, source, function) in enumerate(picked):
        label = f"{MARKER}{index}"
        offset = function.opening
        # Trap immediately after the marker so a hot function cannot fill the
        # test runner's output window before the observation is collected.
        probe = f'\n    dbg("{label}");\n    assert false;\n'
        where = f"{path.relative_to(blood.cwd)}:{line_number(source, offset)} {function.name}"
        try:
            path.write_text(source[:offset] + probe + source[offset:])
            report = blood.tests(owner, "--show-output", allow_failure=True)
            observations = executed_tests(report, owner, allow_failure=True)
            require(observations.keys() == original_tests.keys(), f"{where}: probe changed test selection")
            failed = [observation for observation in observations.values() if observation["stop"] != "Complete"]
            require(len(failed) == report["failed"], f"{where}: inconsistent probe verdicts")
            require(
                all(label in observation.get("stderr", "") and "assertion_failed" in observation.get("detail", "")
                    for observation in failed),
                f"{where}: failure without the function-entry probe\n{failure_details(report)}",
            )
        finally:
            path.write_text(source)
        status = "observed" if failed else "unobserved"
        print(f"  {where}: {status}", flush=True)
        observed += bool(failed)
    print(f"{owner}: observed {observed}/{len(picked)} probed function entries ({len(entries)} eligible)", flush=True)
    return {"instrumented": len(picked), "observed": observed}


def candidates(blood, owner):
    replacements = {"==": "!=", "!=": "==", "true": "false", "false": "true"}
    for path, source, function in package_functions(blood.cwd, owner):
        for token in function.body:
            if token.text in {"==", "!="} or (len(function.body) == 1 and token.text in {"true", "false"}):
                yield path, source, token, replacements[token.text]


def mutation(blood, owner, limit=3):
    original_tests = test_package(blood, owner)
    variants = list(candidates(blood, owner))
    picked = variants[:limit] if limit else variants
    counts = Counter()
    for path, source, token, replacement in picked:
        where = f"{path.relative_to(blood.cwd)}:{line_number(source, token.start)} {token.text} -> {replacement}"
        try:
            path.write_text(source[:token.start] + replacement + source[token.end:])
            status = "unresolved"
            try:
                report = blood.tests(owner, allow_failure=True)
                observations = executed_tests(report, owner, allow_failure=True)
                require(observations.keys() == original_tests.keys(), f"{where}: mutation changed test selection")
                if report.get("ok") and all(observation["stop"] == "Complete" for observation in observations.values()):
                    status = "survived"
                elif any(
                    "assert failed" in observation.get("detail", "") or "assertion_failed" in observation.get("detail", "")
                    for observation in observations.values()
                ):
                    status = "killed"
                if status == "unresolved":
                    print(failure_details(report), flush=True)
            except CheckFailure as error:
                print(error, flush=True)
            print(f"  {where}: {status}", flush=True)
        finally:
            path.write_text(source)
        counts[status] += 1
    print(f"{owner}: {len(picked)}/{len(variants)} candidates, {dict(counts)}", flush=True)
    return counts


def measure(mode, work, limit):
    start = perf_counter()
    # Keep paths such as ../verification valid for existing package tests.
    workspace = work / "blood"
    workspace.mkdir()
    for manifest in ("workspace.blood", "package.lock"):
        shutil.copy2(ROOT / manifest, workspace / manifest)
    ignore = shutil.ignore_patterns(".blood", ".git", "__pycache__", "target")
    for owner in ALLOWED:
        shutil.copytree(ROOT / owner, workspace / owner, ignore=ignore)
    shutil.copytree(ROOT.parent / "verification", work / "verification", ignore=ignore)
    blood = Blood(workspace, work / "measurement-store")
    unresolved = 0
    sample = 3 if limit is None else limit
    for owner in ALLOWED:
        if mode == "coverage":
            coverage(blood, owner, test_package(blood, owner), sample)
        else:
            counts = mutation(blood, owner, sample)
            unresolved += counts["unresolved"]
    print(f"Blood {mode} measurement finished ({elapsed(start)}).", flush=True)
    require(not unresolved, f"{unresolved} mutants had unresolved test outcomes")
