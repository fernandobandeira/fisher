#!/usr/bin/env python3
"""Run the candidate-independent controls on a disposable replay worktree."""

import argparse
import os
from contextlib import contextmanager
from pathlib import Path
import subprocess

SEARCH = "crates/search/tests/staged/iteration_18/predicate.rs"
FISHER = "crates/fisher/tests/staged/iteration_18/mod.rs"
RUNNER = "crates/fisher/tests/transcripts.rs"
CLASSES = "transcript_documents::every_transcript_is_played_or_staged"
COMPARE = "transcript_documents::all_ten_registered_comparisons_reject_a_difference_after_playback"
FALSE_MATE = "iteration_18::the_structural_runner_rejects_a_false_mate_even_with_a_legal_variation"
PROOF = "iteration_18::mates::mate_proof_requires_every_defence"
PREDICATE = "tests::predicate::eligibility_predicate_rejects_the_frozen_forbidden_cases"
BOARD = "tests::predicate::eligibility_positions_match_the_frozen_board_facts"
STRUCTURAL = "transcript_documents::exact_documents_also_run_at_the_default"
MATE_COMMANDS = "iteration_18::commands::mate_commands_stop_at_the_first_qualifying_first_place"

COMPARISONS = (
    "equal_scores",
    "searchmoves_tied_list_order",
    "pondering_changes_no_score",
    "syzygy_options_defaults_castling_right_kept",
    "syzygy_options_defaults_drawn_capture",
    "syzygy_options_defaults_lost_capture",
    "syzygy_options_defaults_won_capture_castling",
    "syzygy_options_defaults_won_capture_mate",
    "syzygy_options_defaults_won_capture",
    "ponder_option_changes_nothing",
)

PREDICATE_FAULTS = (
    ("pieces", "if count <= 7 {", "if count < 7 {", "seven-pieces"),
    ("mover material", "if !has_piece {", "if !has_piece && count == 0 {", "king-and-pawns"),
    ("in check", "if position.is_in_check() {", "if position.is_in_check() && position.legal_moves().is_empty() {", '"id": "in-check"'),
    ("root", "self.ply == 0", "self.ply == u8::MAX", '"id": "root"'),
    ("remaining depth", "self.remaining < 3", "self.remaining < 2", "remaining-depth-2"),
    ("window", "self.beta.checked_sub(self.alpha) != Some(1)", "self.beta.checked_sub(self.alpha).is_none()", "wider-window"),
    ("ordinary beta", "self.beta.unsigned_abs() > 12_751", "self.beta.unsigned_abs() > i32::MAX.unsigned_abs()", "beta-12752"),
    ("evaluation", "self.evaluation < self.beta", "self.remaining < 3 && self.evaluation < self.beta", "evaluation-one-below"),
    ("legal move", "self.position.legal_moves().is_empty()", "self.position.legal_moves().len() > 255", "no-legal-move"),
    ("draw precedence", '(self.drawn, "draw-by-rule")', '(self.drawn && self.ply == 0, "draw-by-rule")', "third-occurrence"),
    ("earlier null move", '(self.below, "below-a-null-move")', '(self.below && self.ply == 0, "below-a-null-move")', '"id": "below-a-null-move"'),
)


def test(root, name, expected_failure=None, environment=None):
    package, target = ("search", ["--lib"]) if name.startswith("tests::") else ("fisher", ["--test", "transcripts"])
    result = subprocess.run(
        ["cargo", "test", "--locked", "-p", package, *target, "--", "--exact", name],
        cwd=root, env=environment, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
    )
    status = "FAILED" if expected_failure else "ok"
    if (
        (result.returncode != 0) != bool(expected_failure)
        or f"test {name} ... {status}" not in result.stdout
        or (expected_failure and expected_failure not in result.stdout)
    ):
        raise AssertionError(result.stdout)
    return result.stdout


@contextmanager
def changed(root, path, edit):
    path = root / path
    original = path.read_bytes()
    replacement = edit(original.decode())
    assert replacement.encode() != original, f"{path}: fault did not change the file"
    path.write_text(replacement)
    try:
        yield
    finally:
        path.write_bytes(original)


def replace_once(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new, 1)


def comparison_fault(text, test_name):
    # Keep both registrations and both replays for a pair. Skip their comparison.
    assert test_name in text
    old = "                    $play($name $(, $other)?)"
    new = (
        f'                    if stringify!($test) == "{test_name}" {{\n'
        "                        play_transcript($name)?;\n"
        "                        $(play_transcript($other)?;)?\n"
        "                        Ok(())\n"
        "                    } else {\n"
        "                        $play($name $(, $other)?)\n"
        "                    }"
    )
    return replace_once(text, old, new)


def node_trace(text, corrupt=False):
    value = "limits.nodes + 1" if corrupt else "limits.nodes"
    text = replace_once(text, "    Ok(limits.nodes)\n}", (
        '    if std::env::var_os("FISHER_ITERATION_18_NODES").is_some() {\n'
        f'        eprintln!("iteration-18 nodes {{}}", {value});\n'
        '    }\n'
        '    Ok(limits.nodes)\n}'
    ))
    return replace_once(text, "        return Ok(0);\n    };", (
        '        if std::env::var_os("FISHER_ITERATION_18_NODES").is_some() {\n'
        '            eprintln!("iteration-18 nodes 0");\n'
        '        }\n'
        '        return Ok(0);\n    };'
    ))


def run(root):
    for name in (CLASSES, COMPARE, FALSE_MATE, PROOF, PREDICATE, BOARD, STRUCTURAL, MATE_COMMANDS):
        test(root, name)
        print(f"intact: {name}", flush=True)
    for fault, path, old, new, name, diagnostic in (
        ("lost prefix", FISHER, "Ok(prefix() + &original)", "Ok(original)", CLASSES, "prefix removal"),
        ("wrong class", FISHER, 'case["class"]).is_none()', 'if path == "uci/sessions/equal-scores.uci" { "default" } else { case["class"] }).is_none()', CLASSES, "searched info in wrong class"),
        ("mate proof bypassed", FISHER, "prove_report(&root, selected, full.multipv, movement, info.score)?;", 'if info.score != "mate -1" { prove_report(&root, selected, full.multipv, movement, info.score)?; }', FALSE_MATE, "called `Result::unwrap_err()` on an `Ok` value"),
    ):
        with changed(root, path, lambda text: replace_once(text, old, new)):
            test(root, name, diagnostic)
        test(root, name)
        print(f"{fault}: {name} / {diagnostic}; intact passes", flush=True)
    for name in COMPARISONS:
        with changed(root, RUNNER, lambda text: comparison_fault(text, name)):
            test(root, COMPARE, "comparison accepted different observations")
        print(f"{name}: registered comparison fault rejected", flush=True)
    test(root, COMPARE)
    for fault, old, new, diagnostic in PREDICATE_FAULTS:
        with changed(root, SEARCH, lambda text: replace_once(text, old, new)):
            test(root, PREDICATE, diagnostic)
        print(f"{fault}: {PREDICATE} / {diagnostic}", flush=True)
    test(root, PREDICATE)
    test(root, BOARD)

    def stop_on_any_place(text):
        text = replace_once(text, "Some((score, [root_move, replies @ ..]))", "Some((_score, [root_move, replies @ ..]))")
        return replace_once(text, "let mate_found = limits.mate_found(*score);",
            "let mate_found = result.variations.iter().any(|(score, _)| limits.mate_found(*score));")

    with changed(root, "crates/deepening/src/lib.rs", stop_on_any_place):
        test(root, MATE_COMMANDS, '"lower-mate": "a1a2 mate -1,c5d4 mate -1"')
    test(root, MATE_COMMANDS)
    print(f"lower-place mate stops early: {MATE_COMMANDS}; intact passes", flush=True)
    environment = os.environ | {"FISHER_ITERATION_18_NODES": "1"}
    deepening = "crates/deepening/src/lib.rs"
    with changed(root, deepening, node_trace):
        test(root, STRUCTURAL, environment=environment)
    with changed(root, deepening, lambda text: node_trace(text, corrupt=True)):
        test(root, STRUCTURAL, "nodes with limit", environment=environment)
    with changed(root, deepening, node_trace):
        test(root, STRUCTURAL, environment=environment)
    print(f"actual node observation: {STRUCTURAL}; over-limit report rejected and intact passes", flush=True)



def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("worktree", type=Path)
    args = parser.parse_args()
    run(args.worktree.resolve())


if __name__ == "__main__":
    main()
