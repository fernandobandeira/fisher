"""Inject faults into the actual root result of disposable reference walks."""

import argparse
from collections import Counter
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory


WALK = Path("crates/search/src/tests/plain_minimax/draws/past_the_horizon.rs")
MODULE = Path("crates/search/src/tests/past_the_horizon.rs")
CUTOFFS = MODULE.with_suffix("") / "cutoffs_inside.rs"
NAME = "tests::past_the_horizon::cutoffs_inside::root_result_faults::"
COSTLY = tuple(f"comparison_corpus_position_{case}" for case in ("broken", "slower", "intact"))
SELECTIONS = {
    "starting_position": ("starting_position",),
    "comparison_corpus_position": COSTLY,
    "all": ("starting_position", *COSTLY),
}

REGRESSION = r"""
pub(in crate::tests) mod root_result_faults {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::Score;
    use rules::Move;

    #[derive(Clone, Copy)]
    enum Change {
        None,
        Drop,
        Add,
        Swap,
        Score,
        LaterScore,
    }

    impl Change {
        fn apply(self, moves: &mut Vec<(Move, Score)>) {
            match self {
                Self::None => {}
                Self::Drop => {
                    assert!(moves.pop().is_some());
                }
                Self::Add => moves.push(*moves.first().expect("root has moves")),
                Self::Swap => moves.swap(0, 1),
                Self::Score => moves.first_mut().expect("root has moves").1 = Score::Centipawns(9999),
                Self::LaterScore => moves.get_mut(2).expect("root has a third move").1 = Score::Centipawns(9999),
            }
        }
    }

    thread_local! {
        static FAULT: Cell<Option<(Position, u8, Horizon, Change)>> = const { Cell::new(None) };
        static OBSERVED: RefCell<Option<(PastTheHorizon, PastTheHorizon)>> = const {
            RefCell::new(None)
        };
    }

    fn current(position: &Position, depth: u8, horizon: Horizon) -> Option<Change> {
        FAULT.get().and_then(|(root, plies, form, change)| {
            (*position == root && depth == plies && horizon == form).then_some(change)
        })
    }

    // Only the disposable fault receives a different top-level answer key.
    // A previously completed intact answer cannot mask the injected fault.
    pub(in crate::tests) fn key(position: &Position, depth: u8, horizon: Horizon) -> u8 {
        current(position, depth, horizon).map_or(0, |change| change as u8)
    }

    pub(in crate::tests) fn mutate(
        position: &Position, depth: u8, horizon: Horizon, moves: &mut Vec<(Move, Score)>,
    ) {
        if let Some(change) = current(position, depth, horizon) {
            change.apply(moves);
        }
    }

    pub(super) fn observed(fast: &PastTheHorizon, slow: &PastTheHorizon) {
        OBSERVED.replace(Some((fast.clone(), slow.clone())));
    }

    fn same_answer(actual: &PastTheHorizon, expected: &PastTheHorizon) {
        assert_eq!(actual.minimax.root_moves, expected.minimax.root_moves);
        assert_eq!(actual.minimax.score, expected.minimax.score);
        assert_eq!(actual.minimax.nodes, expected.minimax.nodes);
        assert_eq!(actual.selective_depth, expected.selective_depth);
        assert_eq!(actual.variations, expected.variations);
    }

    struct Case {
        root: Position,
        depth: u8,
        slower: Horizon,
        broken: Horizon,
    }

    impl Case {
        fn actual(&self, form: Horizon, change: Change) -> Result<(), String> {
            OBSERVED.take();
            FAULT.set(Some((self.root, self.depth, form, change)));
            let found = pin(self.slower, self.broken, Draws::SecondOccurrence, &[], &self.root, self.depth);
            FAULT.set(None);
            found
        }

        fn full(&self, form: Horizon, change: Change) -> (PastTheHorizon, PastTheHorizon) {
            // Use the original, uncached-at-bounds reference entry point.
            let answer = |horizon| {
                let mut result = reference(Draws::SecondOccurrence, horizon, &[], &self.root, self.depth);
                if horizon == form {
                    change.apply(&mut result.minimax.root_moves);
                    result.minimax.score = result.minimax.root_moves.iter().map(|&(_, score)| score)
                        .max_by_key(|&score| score_value(score)).expect("fault leaves root moves");
                }
                result
            };
            (answer(self.broken), answer(self.slower))
        }

        fn diagnostic(&self, fast: &PastTheHorizon, slow: &PastTheHorizon) -> Result<(), String> {
            let label = format!("{} after 0 earlier positions at depth {}", self.root.to_fen(), self.depth);
            pin_answers(&label, self.slower, fast, slow, Draws::SecondOccurrence, &[], &self.root, self.depth)
        }

        fn check(&self, form: Horizon, change: Change, tail: &str) -> TestResult {
            let expected = format!(
                "{} after 0 earlier positions at depth {}: {tail}",
                self.root.to_fen(), self.depth
            );
            let (fast, slow) = self.full(form, change);
            assert_eq!(self.diagnostic(&fast, &slow), Err(expected.clone()));
            let found = self.actual(form, change);
            if std::env::var_os("FISHER_PREVIOUS_CUTOFF_PIN").is_some() {
                let (original_fast, original_slow) = self.full(self.broken, Change::None);
                let intact = self.diagnostic(&original_fast, &original_slow);
                assert_eq!(found, intact);
                assert!(OBSERVED.take().is_none(), "the shortcut should have bypassed both real answers");
                if !matches!(change, Change::None) {
                    assert_ne!(intact, Err(expected.clone()));
                    println!("escaped {expected}, shortcut gave {}", found.expect_err("broken form"));
                }
            } else {
                assert_eq!(found, Err(expected.clone()));
                let (actual_fast, actual_slow) = OBSERVED.take().ok_or("pin did not compare its real root answers")?;
                same_answer(&actual_fast, &fast);
                same_answer(&actual_slow, &slow);
                println!("{expected}");
            }
            Ok(())
        }
    }

    #[test]
    fn starting_position() -> TestResult {
        let broken = Horizon::BrokenCutoffs(CutoffBreakage::RootMovesBounded);
        for slower in [Horizon::LookPast, Horizon::LookPastWithCutoffs] {
            let case = Case { root: Position::starting(), depth: 2, slower, broken };
            for (change, tail) in [
                (Change::None, format!("g1h3 scores cp -6, {slower:?} cp -33")),
                (Change::Drop, format!("19 root moves, {slower:?} has 20")),
                (Change::Add, format!("21 root moves, {slower:?} has 20")),
                (Change::Swap, format!("root move b1c3 where {slower:?} has b1a3")),
                (Change::Score, format!("b1a3 scores cp 9999, {slower:?} cp -38")),
                (Change::LaterScore, format!("g1f3 scores cp 9999, {slower:?} cp 0")),
            ] {
                case.check(broken, change, &tail)?;
            }
            case.check(slower, Change::Drop, &format!("20 root moves, {slower:?} has 19"))?;
        }
        Ok(())
    }

    fn comparison_case() -> Result<Case, Box<dyn Error>> {
        Ok(Case {
            root: perft_position_two()?,
            depth: 1,
            slower: Horizon::LookPastWithCutoffs,
            broken: Horizon::BrokenCutoffs(CutoffBreakage::StandingPatDroppedAtACutoff),
        })
    }

    #[test]
    fn comparison_corpus_position_broken() -> TestResult {
        let case = comparison_case()?;
        case.check(case.broken, Change::Drop, "47 root moves, LookPastWithCutoffs has 48")
    }

    #[test]
    fn comparison_corpus_position_slower() -> TestResult {
        let case = comparison_case()?;
        case.check(case.slower, Change::Drop, "48 root moves, LookPastWithCutoffs has 47")
    }

    #[test]
    fn comparison_corpus_position_intact() -> TestResult {
        let case = comparison_case()?;
        case.check(case.broken, Change::None, "a1b1 scores cp -410, LookPastWithCutoffs cp -302")
    }
}
"""


def substitute(text, before, after):
    if text.count(before) != 1:
        raise ValueError(f"expected one occurrence of {before!r}")
    return text.replace(before, after)


def inject_walk(text):
    test = "crate::tests::past_the_horizon::cutoffs_inside::root_result_faults"
    text = substitute(
        text, "    let key = Key(rules, horizon, fens.collect(), depth);",
        f"    let fault = {test}::key(position, depth, horizon);\n"
        "    let key = Key(rules, horizon, fens.collect(), depth, fault);",
    )
    text = substitute(
        text, "struct Key(Rules, Horizon, Vec<String>, u8);",
        "struct Key(Rules, Horizon, Vec<String>, u8, u8);",
    )
    return substitute(
        text, "        let best = root_moves\n",
        f"        {test}::mutate(position, depth, self.horizon, &mut root_moves);\n"
        "        let best = root_moves\n",
    )


def selections(corpus):
    return tuple(NAME + name for name in SELECTIONS[corpus])


def require_passes(output, names):
    expected = Counter((name, "ok") for name in names)
    observed = Counter(
        re.findall(r"^test (\S+) \.\.\. (.+)$", output, re.MULTILINE)
    )
    running = re.findall(r"^running (\d+) tests?$", output, re.MULTILINE)
    summaries = re.findall(r"^test result: (.+)$", output, re.MULTILINE)
    summary = rf"ok\. {len(names)} passed; 0 failed; 0 ignored; 0 measured; \d+ filtered out; finished in \S+"
    if (observed != expected or running != [str(len(names))]
            or len(summaries) != 1 or not re.fullmatch(summary, summaries[0])):
        raise ValueError(
            f"expected {len(names)} exact passing tests {names}, found {dict(observed)}, "
            f"running {running}, summaries {summaries}"
        )


def self_test():
    def rejects(action, label):
        try:
            action()
        except ValueError as error:
            print(f"{label}: {error}")
        else:
            raise AssertionError(f"{label}: accepted invalid control")

    def log(names):
        count = len(names)
        results = "\n".join(f"test {name} ... ok" for name in names)
        return (f"running {count} tests\n{results}\n"
                f"test result: ok. {count} passed; 0 failed; 0 ignored; 0 measured; "
                "0 filtered out; finished in 0.00s\n")

    for corpus, count in [("starting_position", 1), ("comparison_corpus_position", 3), ("all", 4)]:
        names = selections(corpus)
        assert len(set(names)) == count
        require_passes(log(names), names)
    names = selections("all")
    intact = log(names)
    for label, corrupt in [
        ("empty log", ""),
        ("duplicate name replacing a required name", log((*names[:-1], names[0]))),
        ("unrelated name replacing a required name", log((*names[:-1], "unrelated"))),
        ("ignored name", intact.replace(f"{names[0]} ... ok", f"{names[0]} ... ignored")),
        ("mismatched running count", intact.replace("running 4 tests", "running 3 tests")),
        ("mismatched passed count", intact.replace("4 passed", "3 passed")),
        ("multiple summaries", intact + intact.splitlines()[-1] + "\n"),
    ]:
        rejects(lambda: require_passes(corrupt, names), label)
    for source in ("", "before before"):
        rejects(lambda: substitute(source, "before", "after"), f"duplicate or missing substitution in {source!r}")

    # libtest exits successfully when the filter accidentally selects no tests.
    with TemporaryDirectory() as scratch:
        source = Path(scratch) / "selectors.rs"
        binary = Path(scratch) / "selectors"
        source.write_text("#[test] fn first() {}\n#[test] fn second() {}\n#[test] #[ignore] fn skipped() {}\n")
        subprocess.run(["rustc", "--test", source, "-o", binary], check=True)
        for label, filters, required in [
            ("exact selection", ("first", "second"), ("first", "second")),
            ("zero matches", ("absent",), ("first", "second")),
            ("partial matches", ("first", "absent"), ("first", "second")),
            ("test ignored by libtest", ("skipped",), ("skipped",)),
        ]:
            result = subprocess.run([binary, "--exact", *filters], text=True, capture_output=True, check=True)
            if label == "exact selection":
                require_passes(result.stdout, required)
            else:
                rejects(lambda: require_passes(result.stdout, required), label)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group(required=True)
    options.add_argument("corpus", nargs="?", choices=SELECTIONS)
    options.add_argument("--self-test", action="store_true", help="check the runner and its failure cases")
    parser.add_argument("--previous-pin", action="store_true", help="reproduce escapes in the superseded pin")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    originals = {path: path.read_bytes() for path in (WALK, MODULE, CUTOFFS)}
    updated = {
        WALK: inject_walk(originals[WALK].decode()),
        MODULE: substitute(originals[MODULE].decode(), "\nmod cutoffs_inside;\n", "\npub(super) mod cutoffs_inside;\n"),
        CUTOFFS: substitute(
            originals[CUTOFFS].decode(),
            "    pin_answers(&case, slower, &fast, &slow, draws, earlier, position, depth)",
            "    root_result_faults::observed(&fast, &slow);\n"
            "    pin_answers(&case, slower, &fast, &slow, draws, earlier, position, depth)",
        ) + REGRESSION,
    }
    try:
        for path, text in updated.items():
            path.write_text(text)
        env = dict(os.environ)
        env.pop("FISHER_PREVIOUS_CUTOFF_PIN", None)
        if args.previous_pin:
            env["FISHER_PREVIOUS_CUTOFF_PIN"] = "1"
        names = selections(args.corpus)
        result = subprocess.run(
            ["cargo", "test", "--locked", "--release", "-p", "search", "--lib", "--",
             "--exact", "--show-output", *names], env=env, text=True,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        )
        print(result.stdout, end="")
        result.check_returncode()
        require_passes(result.stdout, names)
    finally:
        for path, original in originals.items():
            path.write_bytes(original)


if __name__ == "__main__":
    main()
