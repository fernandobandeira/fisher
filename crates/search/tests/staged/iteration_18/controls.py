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
FALSE_MATE = "transcript_replay::the_structural_runner_rejects_a_false_mate_even_with_a_legal_variation"
PROOF = "transcript_replay::mates::mate_proof_requires_every_defence"
PREDICATE = "tests::predicate::eligibility_predicate_rejects_the_frozen_forbidden_cases"
BOARD = "tests::predicate::eligibility_positions_match_the_frozen_board_facts"
MULTIPV = "transcript_replay::playback::controls::staged_multipv_rejects_incomplete_extra_and_skipped_reports"
DTZ = "transcript_replay::playback::a_candidate_move_does_not_change_the_common_dtz_repetition_flag"
REPETITION = "transcript_replay::mates::repetition_counts_the_root_for_threefold_but_not_for_a_second_occurrence"
HISTORY = "tests::predecessor_history::replays_all_staged_predecessor_histories"
LEGAL_EP = "tests::predecessor_history::replay_preserves_a_capturable_en_passant_target"
STRUCTURAL = "transcript_documents::exact_documents_also_run_at_the_default"
MATE_COMMANDS = "transcript_replay::commands::mate_commands_stop_at_the_first_qualifying_first_place"
INTERRUPTED_MATE = "transcript_replay::playback::controls::an_interrupted_mate_cannot_replace_the_last_finished_depth"
HELD_MATE = "transcript_replay::playback::controls::a_held_mate_finishes_its_group_but_refuses_a_later_depth"
SIDE_CLOCK = "transcript_replay::playback::controls::only_the_side_to_moves_clock_changes_the_default_depth"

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
    for name in (CLASSES, COMPARE, FALSE_MATE, PROOF, PREDICATE, BOARD, STRUCTURAL, MATE_COMMANDS, MULTIPV, DTZ, REPETITION, HISTORY, LEGAL_EP, INTERRUPTED_MATE, HELD_MATE, SIDE_CLOCK):
        test(root, name)
        print(f"intact: {name}", flush=True)
    for fault, path, old, new, name, diagnostic in (
        ("lost prefix", FISHER, "Ok(prefix() + &original)", "Ok(original)", CLASSES, "prefix removal"),
        ("wrong class", FISHER, '.insert(path.to_owned(), case.required("class"))',
         '.insert(path.to_owned(), if path == "uci/sessions/equal-scores.uci" { "default" } else { case.required("class") })',
         CLASSES, "searched info in wrong class"),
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
        test(root, MATE_COMMANDS, "search ended at depth 2, expected 3")
    test(root, MATE_COMMANDS)
    print(f"lower-place mate stops early: {MATE_COMMANDS}; intact passes", flush=True)
    test_playback_rules(root)
    test_node_counter(root)
    test_mate_boundaries(root)


def test_playback_rules(root):
    playback = "crates/fisher/tests/staged/iteration_18/playback.rs"
    support = "crates/fisher/tests/support/principal_variation.rs"
    mates = "crates/fisher/tests/staged/iteration_18/mates.rs"
    history = "crates/search/tests/staged/iteration_18/history.rs"
    for name, file, old, new, failure in (
        (DTZ, support, "        let dtz = self.root_dtz(child)?;",
         "        let dtz = self.root_dtz(child)?;\n"
         "        let repeated = repeated || line.iter().take(line.len() - 1)"
         ".any(|prior| sameness(prior) == sameness(child));",
         "the two eligible moves belong to the same rank"),
        (REPETITION, mates, "principal_variation::drawn_by_rule(game)",
         "principal_variation::drawn_by_rule(&game.iter().enumerate().filter(|(index, _)| *index != root).map(|(_, board)| board.clone()).collect::<Vec<_>>())",
         "drawn_below_root(&game, 4)"),
        (REPETITION, mates, "game.len() > root + 1", "game.len() > root",
         "assertion failed: !drawn_below_root"),
        (HISTORY, history, 'if index == 3 { "-" } else { word }',
         'if index == usize::MAX { "-" } else { word }', "pawn-root-reached"),
        (LEGAL_EP, history, "if played.en_passant_square().is_some() {",
         "if played.en_passant_square().is_some() && played.halfmove_clock() != 0 {",
         "matches_staged_position(&position, fen)"),
        (SIDE_CLOCK, playback, "Some(Color::White) => wtime.is_some(),",
         "Some(Color::White) => wtime.is_some() || btime.is_some(),",
         "the other clock changed the search"),
    ):
        with changed(root, file, lambda text: replace_once(text, old, new)):
            test(root, name, failure)
        test(root, name)
        print(f"{name}: {failure}; intact passes", flush=True)


def test_node_counter(root):
    environment = os.environ | {"FISHER_ITERATION_18_NODES": "1"}
    deepening = "crates/deepening/src/lib.rs"
    uci = "crates/uci/src/session.rs"
    with changed(root, deepening, node_trace):
        for name in (STRUCTURAL, MATE_COMMANDS):
            test(root, name, environment=environment)
        for limit, name in ((48, STRUCTURAL), (3276, STRUCTURAL), (5000, MATE_COMMANDS)):
            with changed(root, uci, lambda text: replace_once(
                text, "nodes: parameters.nodes,",
                f"nodes: parameters.nodes.map(|n| if n == {limit} {{ n - 1 }} else {{ n }}),",
            )):
                test(root, name, f"node-limited search ended early before {limit} nodes", environment)
            test(root, name, environment=environment)
            print(f"{name}: actual UCI node limit {limit} cut by one; intact passes", flush=True)
        for replacement, diagnostic in (
            ("parameters.depth.map(|n| if n == 5 { 1 } else { n })",
             "search ended at depth 1, expected 5"),
            ("parameters.depth.filter(|_| parameters.nodes != Some(497))",
             "beyond the depth limit"),
        ):
            with changed(root, uci, lambda text: replace_once(
                text, "depth: parameters.depth,", f"depth: {replacement},",
            )):
                test(root, STRUCTURAL, diagnostic, environment)
            test(root, STRUCTURAL, environment=environment)
            print(f"{STRUCTURAL}: {diagnostic}; intact passes", flush=True)
    with changed(root, deepening, lambda text: node_trace(text, corrupt=True)):
        test(root, STRUCTURAL, "nodes with limit", environment=environment)
    with changed(root, deepening, node_trace):
        test(root, STRUCTURAL, environment=environment)
    print(f"actual node observation: {STRUCTURAL}; over-limit report rejected and intact passes", flush=True)


def return_interrupted_ranking(text, fen):
    # Return the real partial ranking if it already contains the mate.
    start = text.index("fn search_root_attempt(")
    end = text.index("\nfn finish_root(", start)
    attempt = text[start:end]
    attempt = replace_once(attempt, "let value = search_move(", "let value = match search_move(")
    attempt = replace_once(attempt, "        )?;\n        let score = -value.score;", (
        "        ) {\n"
        "            Err(DepthError::Interrupted)\n"
        f'                if root.depth == 2 && position.to_fen() == "{fen}"\n'
        "                && ranked.first().is_some_and(|best| best.score >= CHECKMATE - 3) =>\n"
        "            {\n"
        "                return Ok(RootAttempt { score: best_returned, ranked, plies_before_reset });\n"
        "            }\n"
        "            other => other?,\n"
        "        };\n"
        "        let score = -value.score;"
    ))
    return text[:start] + attempt + text[end:]


def read_late_depth_before_stop(text):
    # Give the broken worker a chance to report the next depth before stop
    # can interrupt it. The normal held-move handshake runs after restoration.
    return replace_once(text, "                    session.play_record(command, &mut |_| {})", (
        '                    if name == "go-mate/sessions/go-infinite-mate.uci"\n'
        '                        && matches!(&command, Record::Send(bytes) if bytes == b"stop\\n")\n'
        '                    {\n'
        '                        observe(&mut session, Delimiter::Reply("readyok"), ReportRequirement::None, nodes)?;\n'
        '                    }\n'
        '                    session.play_record(command, &mut |_| {})'
    ))


def test_mate_boundaries(root):
    environment = os.environ | {"FISHER_ITERATION_18_NODES": "1"}
    fixture = root / "verification/expectations/go-mate/sessions/interrupted-depth.uci"
    fen = next(line.removeprefix("> position fen ") for line in fixture.read_text().splitlines()
               if line.startswith("> position fen "))
    with changed(root, "crates/deepening/src/lib.rs", node_trace):
        with changed(root, "crates/search/src/lib.rs", lambda text: return_interrupted_ranking(text, fen)):
            test(root, STRUCTURAL, "interrupted mate search reported depth 2, expected only 1", environment)
        test(root, STRUCTURAL, environment=environment)
    print("interrupted mate: actual partial ranking rejected at 48 nodes; intact passes", flush=True)

    with changed(root, "crates/uci/src/session.rs", lambda text: replace_once(
        text, "mate: parameters.mate,", "mate: if parameters.infinite { None } else { parameters.mate },",
    )):
        with changed(root, FISHER, read_late_depth_before_stop):
            test(root, STRUCTURAL, "after a qualifying first-place mate at depth 1")
    test(root, STRUCTURAL)
    print("held mate: actual ignored mate limit rejected before stop; intact passes", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("worktree", type=Path)
    args = parser.parse_args()
    run(args.worktree.resolve())


if __name__ == "__main__":
    main()
