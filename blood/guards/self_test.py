"""Exercise the guards against isolated passing and deliberately broken copies."""

from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter

from measure import coverage, mutation
from run import Blood, CheckFailure, GLOSSARY, elapsed, executed_tests, require, smoke_binary, test_package
from source import VERSION, check_workspace

EDGES = {"fisher": {"uci"}, "rules": set(), "uci": {"rules"}}
REQUIRED_TESTS = {"rules": ["starting count"], "uci": ["uses an external fixture"]}
MANIFEST = 'Package { name: "uci", deps: [Dep { name: "rules" }] }\n'
RULES = """namespace rules

pub fn is_starting(count: i64) -> bool { count == 20 }
pub fn is_reached() -> bool { true }
"""
UCI = """namespace uci

// tile, piece_type, and movie.to_u8() are ordinary comment text.
priv fn text() -> str { r#"row: col, turn and pieceType"# }
priv fn count() -> str needs { std.sys.Fs } {
    std.sys.Fs.read_text("fixture.txt") ?? ""
}
"""
RULES_TESTS = """namespace rules

test "starting count" { assert is_starting(20) }
"""
UCI_TESTS = """namespace uci

test "uses an external fixture" {
    provide { std.sys.Host } {
        assert count() == "20\\n"
    }
    assert text() == "row: col, turn and pieceType"
    assert rules.is_reached()
}
"""


def rejects(root, path, broken, diagnostic):
    original = path.read_text()
    try:
        path.write_text(broken)
        errors = check_workspace(root, GLOSSARY, EDGES)
        require(any(diagnostic in error for error in errors), f"control missed {diagnostic!r}: {errors}")
        print(f"rejected: {diagnostic}")
    finally:
        path.write_text(original)


def setup(root):
    for owner in EDGES:
        (root / owner).mkdir()
    (root / "workspace.blood").write_text(
        f'Workspace {{ toolchain: "{VERSION}", members: ["fisher", "rules", "uci"] }}\n',
    )
    (root / "package.lock").write_text("Lock { deps: [] }\n")
    (root / "rules/package.blood").write_text('Package { name: "rules" }\n')
    (root / "rules/rules.blood").write_text(RULES)
    (root / "rules/rules_tests.blood").write_text(RULES_TESTS)
    (root / "uci/package.blood").write_text(MANIFEST)
    (root / "uci/uci.blood").write_text(UCI)
    (root / "uci/uci_tests.blood").write_text(UCI_TESTS)
    (root / "fisher/package.blood").write_text('Package { name: "fisher", entry: "fisher.main" }\n')
    (root / "fisher/main.blood").write_text("namespace fisher\n\npub fn main() {}\n")
    (root / "fixture.txt").write_text("20\n")


def source_controls(root):
    require(not (errors := check_workspace(root, GLOSSARY, EDGES)), str(errors))
    rules = root / "rules/rules.blood"
    uci = root / "uci/uci.blood"
    rejects(root, root / "rules/package.blood", 'Package { name: "rules", deps: [Dep { name: "uci" }] }',
            "forbidden dependency rules -> uci")
    rejects(root, root / "uci/package.blood", MANIFEST.replace('name: "rules"', 'name: "rules", source: .Blood'),
            "without source or FFI overrides")
    rejects(root, uci, UCI.replace("namespace uci", "namespace uci.detail"), "namespace must be uci")
    rejects(root, rules, RULES + 'priv fn boundary() -> str { "${uci.count()}" }\n',
            "undeclared package access rules -> uci")
    rejects(root, rules, RULES + "priv fn newPieceType() -> i64 { 0 }\n", "uses 'piece type'")
    rejects(root, rules, RULES + "priv fn small(value: u64) -> u8 { value.to_u8() }\n",
            "to_u8 needs a checked conversion")
    rejects(root, rules, RULES + "// narrowing-allow: to_u8\npriv fn small(value: u64) -> u8 { value.to_u8() }\n",
            "guard exception needs a name and a reason")
    rejects(root, rules, RULES + "priv fn disallowed() { provide { std.Unsafe } {} }\n",
            "native FFI and std.Unsafe are forbidden")
    rejects(root, root / "package.lock", 'Lock { deps: ["other"] }', "lock must contain no external packages")
    extra = root / "extra.blood"
    extra.write_text("namespace rules\n")
    require(any("source does not belong" in error for error in check_workspace(root, GLOSSARY, EDGES)),
            "an unowned engine source was accepted")
    extra.unlink()
    shadow = root / "verification"
    shadow.mkdir()
    require(any("can shadow the pinned fixtures" in error for error in check_workspace(root, GLOSSARY, EDGES)),
            "a workspace verification directory was accepted")
    shadow.rmdir()
    alias = root / "rules/Verification"
    alias.symlink_to(shadow, target_is_directory=True)
    require(any("can shadow the pinned fixtures" in error for error in check_workspace(root, GLOSSARY, EDGES)),
            "a differently cased workspace verification symlink was accepted")
    alias.unlink()
    print("rejected: verification directory and symlink")


def lint_config_controls(root):
    config = '{"allow":["silent_catch"]}\n'
    target = root / "lint-config.txt"
    target.write_text(config)
    for location in ("blood-lint.json", "rules/src/blood-lint.json"):
        path = root / location
        path.parent.mkdir(exist_ok=True)
        diagnostic = f"{path}: Blood lint overrides are forbidden"
        path.write_text(config)
        require(diagnostic in check_workspace(root, GLOSSARY, EDGES), f"accepted lint override at {location}")
        path.unlink()
        path.symlink_to(target)
        require(diagnostic in check_workspace(root, GLOSSARY, EDGES), f"accepted lint override symlink at {location}")
        path.unlink()
        print(f"rejected: lint override and symlink at {location}")
    target.unlink()


def test_inventory_control(blood):
    path = blood.cwd / "rules/rules_tests.blood"
    extra = 'test "new test" { assert !is_starting(21) }\n'
    try:
        path.write_text(RULES_TESTS + extra)
        observed = test_package(blood, "rules")
        require(observed.keys() == {"rules.starting count", "rules.new test"}, "new test was not executed")

        for action, source in (
            ("deletion", "namespace rules\n\n" + extra),
            ("same-count substitution", 'namespace rules\n\ntest "nothing" { assert true }\n' + extra),
        ):
            path.write_text(source)
            try:
                test_package(blood, "rules")
            except CheckFailure as error:
                require(str(error) == "rules: missing required tests: rules.starting count", str(error))
                print(f"rejected: required test {action}")
            else:
                raise CheckFailure(f"accepted required test {action}")
    finally:
        path.write_text(RULES_TESTS)


def fixture_control(blood, fixture):
    first = blood.tests("uci")
    executed_tests(first, "uci")
    fixture.write_text("21\n")
    broken = blood.tests("uci", allow_failure=True)
    observations = executed_tests(broken, "uci", allow_failure=True)
    require(
        all(broken[field] == first[field] for field in ("head", "evaluated")),
        "fixture edit also changed the Blood source head",
    )
    require(
        broken["failed"] == 1 and 'assert failed' in observations["uci.uses an external fixture"]["detail"],
        "changing only the external fixture should fail its assertion",
    )
    fixture.write_text("20\n")
    test_package(blood, "uci")
    print("external fixture: pass, assertion failure at the same source head, pass (0 cached)")


def self_test():
    start = perf_counter()
    with TemporaryDirectory(prefix="fisher-blood-controls-") as temporary:
        root = Path(temporary)
        setup(root)
        source_controls(root)
        lint_config_controls(root)
        blood = Blood(root, root / ".blood/store", required_tests=REQUIRED_TESTS)
        blood.verify_version()
        blood.command("check")
        blood.command("lint")
        executable = root / "fisher-control"
        blood.command("build", "fisher.main", "--release", "-o", str(executable))
        try:
            smoke_binary(executable)
        except CheckFailure as error:
            require("got exit 0, stdout ''" in str(error), str(error))
            print("rejected: release executable exits cleanly without replying to isready")
        else:
            raise CheckFailure("empty release executable passed the UCI smoke check")
        test_package(blood, "rules", "--guard")
        test_inventory_control(blood)
        report = blood.tests("rules")
        executed_tests(report, "rules")
        report["cached"] = 1
        try:
            executed_tests(report, "rules")
        except CheckFailure as error:
            require("cached verdict" in str(error), str(error))
        else:
            raise CheckFailure("cached-report control was accepted")
        fixture_control(blood, root / "fixture.txt")
        counts = mutation(blood, "rules", limit=0)
        require(counts == {"killed": 1, "survived": 1},
                f"owner tests must kill the witnessed mutant and leave the caller-only mutant alive: {counts}")
        result = coverage(blood, "rules", test_package(blood, "rules"), limit=0)
        require(result == {"instrumented": 2, "observed": 1},
                f"owner tests must observe only their own function entry: {result}")
        source = root / "rules/rules.blood"
        source.write_text(RULES.replace("{ true }", "{ false }"))
        caller = blood.tests("uci", allow_failure=True)
        observations = executed_tests(caller, "uci", allow_failure=True)
        require(caller["failed"] == 1 and "assert failed" in observations["uci.uses an external fixture"]["detail"],
                "the caller should catch the mutation that the rules tests missed")
    print(f"Blood guard controls passed ({elapsed(start)}).")
