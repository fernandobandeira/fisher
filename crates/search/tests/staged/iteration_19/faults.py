"""Run independent faults on an activated scratch export, restoring each path."""

import argparse
from contextlib import contextmanager, nullcontext
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[5]
SEARCH = "crates/search/src/lib.rs"
DEEPENING = "crates/deepening/src/lib.rs"
UCI = "crates/uci/src/lib.rs"
READER = "crates/tablebase/src/probe.rs"
TRANSCRIPTS = "crates/fisher/tests/staged/iteration_19/transcripts.rs"

CHECKS = ("search", "--lib", "discovered_and_castling_checks_receive_the_ordinary_depth")
DIRECT = ("search", "--lib", "direct_controls_retain_their_attempts_and_effects")
ROOTS = ("search", "--lib", "the_actual_root_never_reduces_and_the_exact_mode_never_reduces_below_it")
READER_CHECK = ("search", "--lib", "the_real_reader_refuses_the_staged_damaged_files_at_the_staged_positions")
MATES = ("fisher", "--test=transcripts", "exact_transcripts_prove_mates_and_deliver_legal_variations")
SELECTIVE_MATES = ("fisher", "--test=transcripts", "selective_transcripts_prove_mates_and_deliver_legal_variations")
CLAIMS = ("fisher", "--test=transcripts", "the_mate_judge_matches_staged_proofs_for_wins_losses_and_lower_places")
SEARCH_TEST = "crates/search/src/tests/late_move_reduction.rs"
DEEPENING_TEST = "crates/deepening/src/tests/limited_delivery.rs"
REFUSALS = ("search", "--lib", "refusals_interrupt_the_named_attempt_and_restore_the_position")
UCI_DELIVERY = ("fisher", "--test=transcripts", "selective_node_limits_report_only_the_completed_depth_and_ponder")
DEEPENING_DELIVERY = ("deepening", "--lib", "node_limits_return_the_total_and_deliver_only_the_last_finished_depth")

REFUSAL = """            previous_reply.unwrap_or_default(),
            before_node,
        )?;
        #[cfg(test)]
        tests::late_move_reduction_receiving::returned("""
DELIVERY = """        let Some(result) = result else {
            break;
        };"""
PARTIAL_DELIVERY = """        let Some(mut result) = result else {
            break;
        };
        if depth == 5 && limits.node_limit == Some(9263) {
            use rules::Square;
            let root_move = request.position.legal_move(Square::parse("a2").expect("a2"), Square::parse("a3").expect("a3"), None).expect("a2a3");
            let child = request.position.play(root_move).expect("child");
            let reply = child.legal_move(Square::parse("f2").expect("f2"), Square::parse("b2").expect("b2"), None).expect("f2b2");
            result.variations.first_mut().expect("variation").1 = vec![root_move, reply];
        }"""

RECEIVER = """                    let value = search_position(
                        position,
                        ply,
                        bounds,
                        progress,
                        replies,"""
CHECKING = "position.is_in_check() && ply == 2"
MOVE_RETURN = "    tests::observer::retried_move(retried_play, value.plies_before_reset);"
PLAY_MOVE = "    let value = search_played_move(\n        position_and_move,"
BEFORE_PARENT_RETURN = """    let (parent, movement) = position_and_move;
    if ply == 2 && bounds == (12752, 12753) && replies.len() == 3
        && movement.from() == rules::Square::parse("{from_square}").expect("from")
        && movement.to() == rules::Square::parse("{to_square}").expect("to")
    {{
        {effect}
    }}
""" + PLAY_MOVE
EXACT_REPLY = """    let (parent, movement) = position_and_move;
    if !progress.selective_search && ply == 2 && bounds == (-400, -399)
        && value.score >= bounds.1
        && movement.from() == rules::Square::parse("g1").expect("g1")
        && movement.to() == rules::Square::parse("f1").expect("f1")
    {"""
CUTOFF = """            progress.remember_cutoff(
                position,
                ply_index,
                movement,
                cutoff_priority,
                remaining_depth,
            );"""
ROLL_BACK_CREDIT = """            let saved = (ply_index == 1 && beta == -12752 && remaining_depth == 4)
                .then(|| progress.history.clone());
""" + CUTOFF + """
            if let Some(saved) = saved {
                *progress.history = saved;
            }"""
CUTOFF_RESULT = """            best.score = score;
            origin = progress.score_origin;
            improved_move = Some(MoveKey::from(&movement));
            break;"""
PARENT_OFFER = """    progress.remember_value(
        hash,
        improved_move,
        (ply, remaining_depth),
        position.halfmove_clock(),
        value,
        // A table win raised alpha. If no move beat it, remember an upper bound."""
PARENT_RESULT = """    Ok(progress.scored(value, origin))
}

enum NullMoveResult"""
CHILD_HINT = """    let improved_move = if !progress.selective_search && ply == 1 && remaining_depth == 3
        && beta == 400 && value.score < beta && improved_move.is_none()
    {
        best_variation
            .first()
            .and_then(|movement| position.play(*movement))
            .and_then(|child| child.legal_moves().first().map(MoveKey::from))
    } else {
        improved_move
    };
"""
FALSE_FAIL_LOW = """SearchValue {
        score: if ply == 1 && beta == 400 && remaining_depth == 3
            && !progress.selective_search && value.score < beta
        {
            -CHECKMATE + i32::from(u8::MAX)
        } else {
            value.score
        },
        ..value
    }"""
WRITE_SCORE = '                write!(output, "{score}")?;'
HIDE_MATE = """                if multipv.is_some_and(|place| place >= 10)
                    && pv.len() > usize::from(*depth)
                    && matches!(score, SearchScore::Mate { .. })
                {
                    output.write_str("cp 0")?;
                } else {
                    write!(output, "{score}")?;
                }"""

FAULTS = {
    "deepening-copy-byte-drift": (
        "crates/deepening/src/tests/limited_delivery.rs",
        "#![cfg(test)]\n",
        "#![cfg(test)]\n\n",
        ("deepening", "--test=iteration_19_sources",
         "active_limited_delivery_matches_the_staged_source_after_the_test_marker"),
        "limited_delivery.rs: expected the test marker followed by the staged bytes",
    ),
    "child-hint-in-white-parent": (
        SEARCH, PARENT_OFFER, CHILD_HINT + PARENT_OFFER,
        DIRECT, "exact-search: illegal physical parent table hint",
    ),
    "child-hint-in-black-parent": (
        SEARCH, PARENT_OFFER, CHILD_HINT + PARENT_OFFER,
        DIRECT, "exact-search-mirrored: illegal physical parent table hint",
    ),
    "false-mate-in-fail-low-result": (
        SEARCH, PARENT_RESULT, PARENT_RESULT.replace("value, origin", FALSE_FAIL_LOW + ", origin"),
        DIRECT, "exact-search: parent result from the completed replies",
    ),
    "false-mate-in-fail-low-offer": (
        SEARCH, PARENT_OFFER, PARENT_OFFER.replace("        value,", "        " + FALSE_FAIL_LOW + ","),
        DIRECT, "exact-search: parent ordinary table offer from the completed replies",
    ),
    "wrong-parent-cutoff-result": (
        SEARCH, CUTOFF_RESULT,
        CUTOFF_RESULT.replace(
            "best.score = score;",
            """best.score = if ply == 1 && beta <= -12751 && remaining_depth == 4 && tried >= 3 {
                value.score
            } else {
                score
            };""",
        ),
        DIRECT, "beta-minus-12752: parent result from the completed replies",
    ),
    "wrong-parent-table-offer": (
        SEARCH, PARENT_OFFER,
        PARENT_OFFER.replace(
            "        value,",
            """        SearchValue {
            score: if ply == 1 && beta <= -12751 && remaining_depth == 4 && value.score >= beta
                && improved_move.is_some()
            {
                -value.score
            } else {
                value.score
            },
            ..value
        },""",
        ),
        DIRECT, "beta-minus-12752: parent ordinary table offer from the completed replies",
    ),
    "white-parent-credit-rolled-back": (
        SEARCH, CUTOFF, ROLL_BACK_CREDIT,
        DIRECT, "beta-minus-12752: retained parent history credit for White g1f1",
    ),
    "black-parent-credit-rolled-back": (
        SEARCH, CUTOFF, ROLL_BACK_CREDIT,
        DIRECT, "beta-minus-12752-mirrored: retained parent history credit for Black g8f8",
    ),
    "parent-killer-before-return": (
        SEARCH, PLAY_MOVE,
        BEFORE_PARENT_RETURN.format(
            from_square="g1", to_square="f1",
            effect='progress.killers.get_mut(1).expect("killer slot").remember(movement);',
        ).replace("let (parent,", "let (_parent,"),
        DIRECT, "beta-minus-12752: killer write before the parent move returned",
    ),
    "parent-table-before-return": (
        SEARCH, PLAY_MOVE,
        BEFORE_PARENT_RETURN.format(
            from_square="a2", to_square="a4",
            effect="""progress.remember_value(parent.position_hash(), Some(MoveKey::from(&movement)),
            (1, 4), parent.halfmove_clock(), SearchValue::at_position(-12752), (-12753, -12752));""",
        ),
        DIRECT, "beta-minus-12752: table write before the parent move returned",
    ),
    "raw-parent-table-before-return": (
        SEARCH, PLAY_MOVE,
        BEFORE_PARENT_RETURN.format(
            from_square="a2", to_square="a4",
            effect="""progress.table.remember_value(parent.position_hash(), Some(MoveKey::from(&movement)),
            (1, 4), parent.halfmove_clock(), (SearchValue::at_position(-12752), (-12753, -12752)),
            progress.probes_below_root());""",
        ),
        DIRECT, "beta-minus-12752: actual parent table writes",
    ),
    "history-credit-before-return": (
        SEARCH, MOVE_RETURN,
        f"""{MOVE_RETURN}
{EXACT_REPLY}
        progress.history.remember(parent.side_to_move(), movement, 3);
    }}""",
        DIRECT, "exact-search: actual parent history credits",
    ),
    "invisible-parent-killer": (
        SEARCH, MOVE_RETURN,
        f"""{MOVE_RETURN}
{EXACT_REPLY}
        let wrong = Position::starting().legal_move(
            rules::Square::parse("e2").expect("e2"),
            rules::Square::parse("e4").expect("e4"), None).expect("e2e4");
        assert!(!parent.legal_moves().contains(&wrong));
        progress.killers.get_mut(1).expect("killer slot").remember(wrong);
    }}""",
        DIRECT, "exact-search: physical killer slots at ply 1",
    ),
    "extra-shorter-check": (
        SEARCH, RECEIVER,
        f"""                    let remaining = replies.len() - usize::from({CHECKING});
{RECEIVER.removesuffix("replies,")}&mut replies[..remaining],""",
        CHECKS, "discovered-check #4 d6b5: only receiving position, ply and depth",
    ),
    "wrong-receiving-ply": (
        SEARCH, RECEIVER,
        RECEIVER.replace("                        ply,", f"                        ply + u8::from({CHECKING}),"),
        CHECKS, "discovered-check #4 d6b5: only receiving position, ply and depth",
    ),
    "wrong-receiving-bounds": (
        SEARCH, RECEIVER,
        RECEIVER.replace("                        bounds,", f"                        (bounds.0 - i32::from({CHECKING}), bounds.1),"),
        CHECKS, "discovered-check #4 d6b5: only receiving bounds",
    ),
    "lookup-miss-omitted": (
        SEARCH, "        self.table.probe_value_with_repetition(",
        """        if position.is_in_check() && depth.0 == 2 {
            return (None, None);
        }
        self.table.probe_value_with_repetition(""",
        CHECKS, "discovered-check #4 d6b5: missing actual lookup",
    ),
    "reply-on-path-twice": (
        SEARCH, """        progress.earlier.push(position);
        let result = search(position, progress);
        progress.earlier.pop();""",
        f"""        progress.earlier.push(position);
        if {CHECKING} {{
            progress.earlier.push(position);
        }}
        let result = search(position, progress);
        progress.earlier.pop();
        if {CHECKING} {{
            progress.earlier.pop();
        }}""",
        CHECKS, "discovered-check #4 d6b5: only holds the reply once",
    ),
    "leaked-position": (
        SEARCH, """        let result = search(position, progress);
        progress.earlier.pop();""",
        f"""        let result = search(position, progress);
        if !({CHECKING}) {{
            progress.earlier.pop();
        }}""",
        CHECKS, "earlier positions leaked",
    ),
    "double-charge": (
        SEARCH, "    progress.nodes += 1;\n    progress.selective_depth",
        "    progress.nodes += 2;\n    progress.selective_depth",
        DIRECT, "one charge and draw decision per play",
    ),
    "draw-decision-twice": (
        SEARCH, """    search_reached(&position, ply, progress, |position, progress| {
        search(position, progress, before_node)
    })""",
        """    search_reached(&position, ply, progress, |position, progress| {
        search_reached(position, ply, progress, |position, progress| {
            search(position, progress, before_node)
        })
    })""",
        DIRECT, "one charge and draw decision per play",
    ),
    "reply-reset-lost": (
        SEARCH, """        let plies_before_reset = if played.halfmove_clock() == 0 {
            0""",
        """        let plies_before_reset = if played.halfmove_clock() == 0 {
            1""",
        DIRECT, "max of attempts with the move applied once",
    ),
    "length-adjusted-twice": (
        SEARCH, "    .map(|value| value.before_move(&position))",
        "    .map(|value| value.before_move(&position).before_move(&position))",
        DIRECT, "the same play adjusted the length twice",
    ),
    "ordinary-write-omitted": (
        SEARCH, """        if !self.below_null_move {
            self.table.remember_value(""",
        """        if !self.below_null_move && depth.0 == 99 {
            self.table.remember_value(""",
        DIRECT, "ordinary writes from this attempt",
    ),
    "mode-ignored": (
        SEARCH, "    progress.selective_search = selective;\n    if let RootTablebase",
        "    progress.selective_search = true;\n    if let RootTablebase",
        ROOTS, "actual root receiving search mode",
    ),
    "reader-error-swallowed": (
        READER, "        self.wdl(position, &board)?\n            .map(|result| Wdl::from_value(result.value))",
        "        self.wdl(position, &board).unwrap_or(None)\n            .map(|result| Wdl::from_value(result.value))",
        READER_CHECK, "called `Result::unwrap_err()` on an `Ok` value",
    ),
    "finished-too-soon": (
        DEEPENING, "        if mate_found {", "        if mate_found || depth == 1 {",
        MATES, "wrong stopping depth",
    ),
    "proved-loss-does-not-stop": (
        DEEPENING, "        let mate_found = limits.mate_found(*score);",
        """        let mate_found = limits.mate_found(*score)
            && !matches!(score, Score::Mate { winning: false, .. });""",
        MATES, "the first proved mate did not stop the search",
    ),
    "illegal-variation": (
        UCI, '                    output.write_str(" pv")?;',
        '                    output.write_str(" pv a1a1")?;',
        MATES, "illegal variation move a1a1",
    ),
    "wrong-ponder": (
        UCI, 'write!(output, "bestmove {best_move} ponder {ponder_move}")',
        'write!(output, "bestmove {best_move} ponder {best_move}", best_move = best_move).map(|()| std::hint::black_box(ponder_move)).map(drop)',
        MATES, "bestmove and ponder",
    ),
    "killer-on-refusal": (
        SEARCH, REFUSAL,
        REFUSAL.replace(")?;", """).inspect_err(|error| {
            if ply == 1 && matches!(error, DepthError::Interrupted) {
                progress.killers.get_mut(ply_index).expect("killer slot").remember(movement);
            }
        })?;"""),
        REFUSALS, "either parent killer slot changed",
    ),
    "killer-write-rolled-back-on-refusal": (
        SEARCH, REFUSAL,
        REFUSAL.replace(")?;", """).inspect_err(|error| {
            if ply == 1 && matches!(error, DepthError::Interrupted) {
                let killer = progress.killers.get_mut(ply_index).expect("killer slot");
                let saved = *killer;
                killer.remember(movement);
                *killer = saved;
            }
        })?;"""),
        REFUSALS, "equal-to-beta: killer write before the parent move returned",
    ),
    "table-write-on-refusal": (
        SEARCH, REFUSAL,
        REFUSAL.replace(")?;", """).inspect_err(|error| {
            if ply == 1 && matches!(error, DepthError::Interrupted) {
                progress.remember_value(hash, None, (ply, remaining_depth), position.halfmove_clock(),
                    SearchValue::at_position(0), window);
            }
        })?;"""),
        REFUSALS, "parent table entry changed",
    ),
    "finished-entries-cleared-on-refusal": (
        SEARCH, REFUSAL,
        REFUSAL.replace(")?;", """).inspect_err(|error| {
            if ply == 1 && matches!(error, DepthError::Interrupted) {
                progress.table.clear();
            }
        })?;"""),
        REFUSALS, "table at failure changed during unwind",
    ),
    "range-bypasses-score-kind": (
        UCI, '                write!(output, "{score}")?;',
        """                if *multipv == Some(3) {
                    output.write_str("cp 99995")?;
                } else {
                    write!(output, "{score}")?;
                }""",
        MATES, "cp 99995 lies in the range of mate scores",
    ),
    "two-scores-in-one-report": (
        UCI, '                write!(output, "{score}")?;',
        """                if *multipv == Some(3) {
                    output.write_str("cp 0 score mate 3")?;
                } else {
                    write!(output, "{score}")?;
                }""",
        MATES, "cp 0 score mate 3",
    ),
    "out-of-range-mate-distance": (
        UCI, '                write!(output, "{score}")?;',
        """                if *multipv == Some(3) {
                    output.write_str("mate 200")?;
                } else {
                    write!(output, "{score}")?;
                }""",
        MATES, "mate 200 is 399 plies, more than a mate distance holds",
    ),
    "out-of-range-delivery-score": (
        UCI, '                write!(output, "{score}")?;',
        '                output.write_str("cp 99995")?; let _score = score;',
        UCI_DELIVERY, "cp 99995 lies in the range of mate scores",
    ),
    "hide-past-horizon-exact-mate": (
        UCI, WRITE_SCORE, HIDE_MATE, MATES, "checkmating variation requires a mate score",
    ),
    "hide-past-horizon-selective-mate": (
        UCI, WRITE_SCORE, HIDE_MATE, SELECTIVE_MATES, "checkmating variation requires a mate score",
    ),
    "repeating-mate-variation": (
        TRANSCRIPTS, "        reports.push(line);",
        """        let staged = cases(corpus!("sessions")).into_iter()
            .find(|case| case.field("name") == "win-knight-and-rook-1")
            .unwrap_or_else(|| unreachable!("the staged mate session"));
        let line = if fen == staged.field("fen") && go == staged.field("go")
            && line.starts_with("info depth 5 ")
        {
            let (prefix, after) = line.split_once(" score ").unwrap_or_else(|| unreachable!("score"));
            let (_, after) = after.split_once(" nodes ").unwrap_or_else(|| unreachable!("nodes"));
            let (nodes, _) = after.split_once(" pv ").unwrap_or_else(|| unreachable!("pv"));
            format!("{prefix} score mate 5 nodes {nodes} pv c6e5 g4e2 e5c6 e2g4 c6e5 g4e2 f7f8q e2d1 g6h6")
        } else {
            line
        };
        reports.push(line);""",
        MATES, "win-knight-and-rook-1: mate variation drew",
    ),
    "partial-uci-delivery": (
        DEEPENING, DELIVERY, PARTIAL_DELIVERY,
        UCI_DELIVERY, "interrupted result differs from the fresh completed-depth search",
    ),
    "partial-deepening-delivery": (
        DEEPENING, DELIVERY, PARTIAL_DELIVERY,
        DEEPENING_DELIVERY, "interrupted result differs from the fresh completed-depth search",
    ),
    "table-directory-claimed-before-create": (
        SEARCH_TEST, "        std::fs::create_dir(&path)?;\n        Ok(Self(path))",
        "        let owned = Self(path);\n        std::fs::create_dir(&owned.0)?;\n        Ok(owned)",
        ("search", "--lib", "a_colliding_table_directory_keeps_its_owner_and_contents"),
        "collision lost the first directory's sentinel",
    ),
    "false-first-place-loss": (
        TRANSCRIPTS, "if mate < 0 && place == 1", "if mate < 0 && place == 0",
        CLAIMS, '"verdict": "false"',
    ),
}


def test(command, release):
    crate, target, name = command
    profile = ("--release",) if release else ()
    return subprocess.run(
        ["cargo", "test", "--locked", *profile, "-p", crate, target, name, "--", "--nocapture"],
        cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )


QUESTION_CASE = '    for case in cases(corpus!("questions")) {\n        let id = case.field("id");'
STOP_CASE = 'for case in cases(corpus!("stops")) {'
FOCUS = {
    "child-hint-in-white-parent": (
        SEARCH_TEST, QUESTION_CASE,
        QUESTION_CASE + '\n        if id != "exact-search" { continue; }',
    ),
    "child-hint-in-black-parent": (
        SEARCH_TEST, QUESTION_CASE,
        QUESTION_CASE + '\n        if id != "exact-search-mirrored" { continue; }',
    ),
    "false-mate-in-fail-low-result": (
        SEARCH_TEST, QUESTION_CASE,
        QUESTION_CASE + '\n        if id != "exact-search" { continue; }',
    ),
    "false-mate-in-fail-low-offer": (
        SEARCH_TEST, QUESTION_CASE,
        QUESTION_CASE + '\n        if id != "exact-search" { continue; }',
    ),
    "wrong-parent-cutoff-result": (
        SEARCH_TEST, QUESTION_CASE,
        QUESTION_CASE + '\n        if id != "beta-minus-12752" { continue; }',
    ),
    "wrong-parent-table-offer": (
        SEARCH_TEST, QUESTION_CASE,
        QUESTION_CASE + '\n        if id != "beta-minus-12752" { continue; }',
    ),
    "killer-write-rolled-back-on-refusal": (
        SEARCH_TEST, STOP_CASE, STOP_CASE.replace(")) {", ")).take(1) {"),
    ),
    "white-parent-credit-rolled-back": (
        SEARCH_TEST, QUESTION_CASE,
        QUESTION_CASE + '\n        if id != "beta-minus-12752" { continue; }',
    ),
    "black-parent-credit-rolled-back": (
        SEARCH_TEST, QUESTION_CASE,
        QUESTION_CASE + '\n        if id != "beta-minus-12752-mirrored" { continue; }',
    ),
    "finished-entries-cleared-on-refusal": (
        SEARCH_TEST, 'for case in cases(corpus!("stops")) {',
        'for case in cases(corpus!("stops")).take(1) {',
    ),
    "killer-on-refusal": (
        SEARCH_TEST, 'for case in cases(corpus!("stops")) {',
        'for case in cases(corpus!("stops")).take(1) {',
    ),
    "table-write-on-refusal": (
        SEARCH_TEST, 'for case in cases(corpus!("stops")) {',
        'for case in cases(corpus!("stops")).take(1) {',
    ),
    "out-of-range-delivery-score": (
        TRANSCRIPTS, 'for case in cases(corpus!("delivery")) {',
        'for case in cases(corpus!("delivery")).into_iter().take(1) {',
    ),
    "partial-uci-delivery": (
        TRANSCRIPTS, 'for case in cases(corpus!("delivery")) {',
        'for case in cases(corpus!("delivery")).into_iter().take(1) {',
    ),
    "partial-deepening-delivery": (
        DEEPENING_TEST, 'for line in cases {', 'for line in cases.take(1) {',
    ),
}


@contextmanager
def replace(relative, old, replacement):
    path = ROOT / relative
    original = path.read_bytes()
    encoded = old.encode()
    if original.count(encoded) != 1:
        raise ValueError(f"source edit did not match once in {relative}: {old!r}")
    try:
        path.write_bytes(original.replace(encoded, replacement.encode()))
        yield
    finally:
        path.write_bytes(original)


def run_fault(name, log_directory, release):
    relative, old, replacement, command, expected = FAULTS[name]
    focus = replace(*FOCUS[name]) if name in FOCUS else nullcontext()
    with focus:
        with replace(relative, old, replacement):
            result = test(command, release)
        restored = test(command, release)
    (log_directory / f"{name}-fault.log").write_text(result.stdout)
    (log_directory / f"{name}-restored.log").write_text(restored.stdout)
    if result.returncode == 0 or "running 1 test" not in result.stdout or expected not in result.stdout:
        raise ValueError(f"{name}: fault did not reach its intended failure (see logs)")
    if restored.returncode != 0 or "1 passed; 0 failed" not in restored.stdout:
        raise ValueError(f"{name}: the same test did not pass after restoration (see logs)")
    print(f"{name}: {command[-1]} failed at {expected!r}, then passed", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true")
    parser.add_argument("logs", type=Path)
    def known_fault(name):
        if name not in FAULTS:
            raise argparse.ArgumentTypeError(f"unknown fault {name!r}; choose from {', '.join(FAULTS)}")
        return name

    parser.add_argument("fault", nargs="*", type=known_fault, metavar="FAULT")
    args = parser.parse_args()
    source_check = Path(__file__).with_name("activate.py")
    subprocess.run(["python3", str(source_check), "check"], check=True)
    args.logs.mkdir(parents=True, exist_ok=True)
    for name in args.fault or FAULTS:
        run_fault(name, args.logs, args.release)
    subprocess.run(["python3", str(source_check), "check"], check=True)


if __name__ == "__main__":
    main()
