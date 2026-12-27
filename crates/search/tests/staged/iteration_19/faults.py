"""Run independent faults on an activated scratch export, restoring each path."""

import argparse
from contextlib import contextmanager, nullcontext
from pathlib import Path
import subprocess
from textwrap import indent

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

BEFORE_ADMISSION = "    tests::observer::before_ask(progress.nodes);"
PLAYED_POSITION = "    let position = play_legal_move(position, movement);"
ROOT_REQUEST = """        let value = search_move(
            (position, movement),
            1,"""
ROOT_MOVE_RETURN = ROOT_REQUEST + """
            ((-beta, -alpha), false),
            progress,
            &mut replies,
            previous_reply.unwrap_or_default(),
            before_node,
        )?;"""
INNER_REQUEST = """        let value = search_move(
            (position, movement),
            ply + 1,
            ((-beta, -reply_alpha), narrow),"""
SELECTION = """        #[cfg(test)]
        tests::late_move_reduction_receiving::chosen(
            (tried + 1, index + 1),
            movement,
            priority,
            progress.nodes,
        );
"""
SELECT_AND_REQUEST = SELECTION + """        let wins_tie = best.wins_tie(alpha, index, priority);
        let reply_alpha = alpha.max(best.score) - i32::from(wins_tie);
        let has_room_to_retry = (2..).contains(&beta.saturating_sub(reply_alpha));
        let narrow = use_principal_variation_search && tried > 0 && has_room_to_retry;
        #[cfg(test)]
        record_trial(|| TrialEvent::MoveOrder {
            ply,
            killer_index,
            remaining: remaining_depth,
            pvs_enabled: use_principal_variation_search,
            narrow,
        });
        #[cfg(test)]
        record_trial(|| TrialEvent::LegalSearch {
            position: hash,
            ply,
        });
""" + INNER_REQUEST + """
            progress,
            replies,
            previous_reply.unwrap_or_default(),
            before_node,
        )?;"""
RECEIVING_POSITION = """                    let value = search_position(
                        position,
                        ply,
                        bounds,"""
NULL_POSITION = """    let Some(switched) = position.after_null_move() else {
        return Ok(NullMoveResult::Continue(0));
    };"""

WHITE_QUESTION = "1n4k1/p6p/8/8/8/8/P6P/1N4K1 w - - 0 1"
BLACK_QUESTION = "1n4k1/p6p/8/8/8/8/P6P/1N4K1 b - - 0 1"
KNIGHT_ROOT = "8/p4P1k/2N3R1/8/1p2p1b1/8/2P1P2K/8 w - - 0 1"
MIRRORED_ROOT = "8/2p1p2k/8/1P2P1B1/8/2n3r1/P4p1K/8 b - - 0 1"
RECURSIVE_POSITION = "5Q2/p7/2N3k1/8/1p2p1b1/8/2P1P2K/8 w - - 0 2"
NULL_BOARD = "4k3/3R4/1q2p3/7p/4P3/K7/1r5P/8 b - - 0 2"
RECEIVED_BOARD = "5N1k/p7/2N3R1/8/1p2p1b1/8/2P1P2K/8 w - - 1 2"
FIRST_ROOT_REQUEST = (
    "depth == 1 && progress.selective_search && progress.nodes == 0\n"
    f'            && position.to_fen() == "{KNIGHT_ROOT}"'
)


def wrong_position(before, after, condition):
    return BEFORE_ADMISSION + f"""
    let alternate = ({condition} && position.to_fen() == "{before}")
        .then(|| Position::from_fen("{after}").unwrap());
    if let Some(alternate) = &alternate {{
        assert!(alternate.play(movement).is_some());
        eprintln!("play control: charge {{}}, ply {{ply}}, move {{movement:?}}", progress.nodes);
    }}
    let position = alternate.as_ref().unwrap_or(position);"""


def root_exit_fault(clock, interrupted):
    condition = f"        let control = count == 1 && {FIRST_ROOT_REQUEST};\n"
    request = ROOT_MOVE_RETURN
    if clock:
        alternate = KNIGHT_ROOT.replace(" - 0 1", " - 42 1")
        condition += f"""        let alternate = control.then(|| Position::from_fen("{alternate}").unwrap());
        if control {{
            eprintln!("play control: clock changed at charge {{}} for {{movement:?}}", progress.nodes);
        }}
"""
        request = request.replace("(position, movement)", "(alternate.as_ref().unwrap_or(position), movement)")
    if interrupted:
        request += """
        if control {
            assert_eq!(progress.nodes, 1);
            eprintln!("play control: stopped after the root move at charge {}", progress.nodes);
            return Err(DepthError::Interrupted);
        }"""
    return condition + request


def request_before_selection():
    request = SELECT_AND_REQUEST.removeprefix(SELECTION)
    request = request.replace("(position, movement)", "(position, requested)")
    request = request.removesuffix("?;") + ";"
    late = SELECTION.replace("progress.nodes,", "charged,")
    return """        let early = ply == 1 && remaining_depth == 1 && tried == 0 && progress.nodes == 6
            && position.to_fen() == "8/p4P1k/2N5/8/1p2p1R1/8/2P1P2K/8 b - - 0 1";
        let charged = progress.nodes;
        let requested = if early {
            let alternate = moves.iter().copied().find(|candidate| *candidate != movement).unwrap();
            assert!(position.play(alternate).is_some());
            alternate
        } else {
            movement
        };
        if !early {
""" + indent(SELECTION, "    ") + "        }\n" + request + """
        if early {
            eprintln!(
                "play control: requested {requested:?} before selecting {movement:?} at charge {charged}, refused {}",
                matches!(&value, Err(DepthError::Interrupted))
            );
""" + indent(late, "    ") + """        }
        let value = value?;"""


NEW_PLAY_FAULTS = {
    "request-before-selection": (
        SEARCH, SELECT_AND_REQUEST, request_before_selection(),
        ROOTS, "admission 7 at charge 6: missing selection before an ordered request",
    ),
    "clock-before-first-root-move": (
        SEARCH, ROOT_MOVE_RETURN, root_exit_fault(clock=True, interrupted=False),
        ROOTS, "admission 1 at charge 0: enclosing position",
    ),
    "interrupted-unlimited-root": (
        SEARCH, ROOT_MOVE_RETURN, root_exit_fault(clock=False, interrupted=True),
        ROOTS, "unlimited depth interrupted",
    ),
    "clock-and-interrupted-unlimited-root": (
        SEARCH, ROOT_MOVE_RETURN, root_exit_fault(clock=True, interrupted=True),
        ROOTS, "admission 1 at charge 0: enclosing position",
    ),
    "empty-zero-limit-refusal": (
        SEARCH, ROOT_REQUEST,
        f"""        if count == 2 && {FIRST_ROOT_REQUEST} {{
            eprintln!("play control: stopped before the zero-limit request at charge {{}}", progress.nodes);
            return Err(DepthError::Interrupted);
        }}
""" + ROOT_REQUEST,
        ROOTS, "interruption requires one callback refusal",
    ),
    "refused-white-board": (
        SEARCH, BEFORE_ADMISSION, wrong_position(
            WHITE_QUESTION, "1n4k1/p6p/8/8/8/7P/P7/1N4K1 w - - 0 1",
            "ply == 2 && progress.nodes == 35",
        ), REFUSALS, "equal-to-beta: admission 36 at charge 35: enclosing position",
    ),
    "refused-black-board": (
        SEARCH, BEFORE_ADMISSION, wrong_position(
            BLACK_QUESTION, "1n4k1/p7/7p/8/8/8/P6P/1N4K1 b - - 0 1",
            "ply == 2 && progress.nodes == 35",
        ), REFUSALS, "equal-to-beta-mirrored: admission 36 at charge 35: enclosing position",
    ),
    "refused-wrong-ply": (
        SEARCH, BEFORE_ADMISSION, BEFORE_ADMISSION + f"""
    let ply = if ply == 2 && progress.nodes == 35 && position.to_fen() == "{WHITE_QUESTION}" {{
        eprintln!("play control: wrong next ply at charge {{}}", progress.nodes);
        ply + 1
    }} else {{ ply }};""",
        REFUSALS, "equal-to-beta: admission 36 at charge 35: next ply",
    ),
    "clock-before-white-reset": (
        SEARCH, BEFORE_ADMISSION, wrong_position(
            KNIGHT_ROOT, KNIGHT_ROOT.replace(" - 0 1", " - 42 1"),
            "progress.selective_search && ply == 1 && progress.nodes == 3",
        ), ROOTS, "admission 4 at charge 3: enclosing position",
    ),
    "clock-before-black-reset": (
        SEARCH, BEFORE_ADMISSION, wrong_position(
            MIRRORED_ROOT, MIRRORED_ROOT.replace(" - 0 1", " - 42 1"),
            "progress.selective_search && ply == 1 && progress.nodes == 3",
        ), ROOTS, "admission 4 at charge 3: enclosing position",
    ),
    "illegal-actual-root-refusal": (
        SEARCH, ROOT_REQUEST,
        f"""        let requested = if count > 1 && progress.nodes == 0
            && position.to_fen() == "{KNIGHT_ROOT}"
        {{
            eprintln!("play control: illegal actual-root request");
            *Position::starting().legal_moves().iter()
                .find(|&&movement| position.play(movement).is_none()).unwrap()
        }} else {{ movement }};
""" + ROOT_REQUEST.replace("(position, movement)", "(position, requested)"),
        ROOTS, "win-knight-and-rook: admission 1 at charge 0: illegal requested move",
    ),
    "wrong-actual-root-board": (
        SEARCH, ROOT_REQUEST,
        f"""        let alternate = (count > 1 && progress.nodes == 0
            && position.to_fen() == "{KNIGHT_ROOT}")
            .then(|| Position::from_fen("8/p4P1k/2N3R1/8/1p2p1b1/2P5/4P2K/8 w - - 0 1").unwrap());
        if let Some(alternate) = &alternate {{
            assert!(alternate.play(movement).is_some());
            eprintln!("play control: wrong actual-root board before refusal");
        }}
""" + ROOT_REQUEST.replace("(position, movement)", "(alternate.as_ref().unwrap_or(position), movement)"),
        ROOTS, "win-knight-and-rook: admission 1 at charge 0: enclosing position",
    ),
    "different-ordered-play": (
        SEARCH, INNER_REQUEST,
        """        let requested = if ply == 1 && remaining_depth == 1 && tried == 0 {
            moves.iter().copied().find(|candidate| *candidate != movement).unwrap_or(movement)
        } else {
            movement
        };
        if requested != movement {
            eprintln!("play control: selected {movement:?}, requested {requested:?} at charge {}", progress.nodes);
        }
""" + INNER_REQUEST.replace("(position, movement)", "(position, requested)"),
        ROOTS, ": selected move",
    ),
    "wrong-accepted-successor": (
        SEARCH, PLAYED_POSITION, PLAYED_POSITION + f"""
    let position = if ply == 3 && progress.nodes == 6
        && position.to_fen() == "5Q2/N7/6k1/8/1p2p1b1/8/2P1P2K/8 b - - 0 2"
    {{
        eprintln!("play control: changed reached board after charge 5");
        Position::from_fen("5Q2/N7/6k1/8/1p2p1b1/2P5/4P2K/8 b - - 0 2").unwrap()
    }} else {{ position }};""",
        ROOTS, "admission 6 at charge 5: reached position: enclosing position",
    ),
    "recursive-play-from-ancestor": (
        SEARCH, BEFORE_ADMISSION, wrong_position(
            RECURSIVE_POSITION, KNIGHT_ROOT,
            "progress.selective_search && ply == 3 && progress.nodes == 5",
        ), ROOTS, "admission 6 at charge 5: enclosing position",
    ),
    "recursive-refusal-from-ancestor": (
        SEARCH, BEFORE_ADMISSION, wrong_position(
            RECURSIVE_POSITION, KNIGHT_ROOT,
            "progress.selective_search && ply == 3 && progress.nodes == 5",
        ), ROOTS, "admission 6 at charge 5: enclosing position",
    ),
    "wrong-receiving-position": (
        SEARCH, RECEIVING_POSITION,
        f"""                    let alternate = (progress.selective_search && ply == 2
                        && position.to_fen() == "{RECEIVED_BOARD}")
                        .then(|| Position::from_fen("{RECEIVED_BOARD.replace(' - 1 2', ' - 42 2')}").unwrap());
                    if alternate.is_some() {{
                        eprintln!("play control: changed receiver after charge {{}}", progress.nodes);
                    }}
""" + RECEIVING_POSITION.replace("                        position,", "                        alternate.as_ref().unwrap_or(position),"),
        ROOTS, "after admission 2: enclosing position",
    ),
    "wrong-null-transition": (
        SEARCH, NULL_POSITION, NULL_POSITION + f"""
    let switched = if switched.to_fen() == "{NULL_BOARD}" {{
        eprintln!("play control: changed null receiver at charge {{}}", progress.nodes);
        Position::from_fen("{NULL_BOARD.replace(' - 0 2', ' - 42 2')}").unwrap()
    }} else {{ switched }};""",
        ROOTS, ": null receiver ",
    ),
}

FAULTS = {
    **NEW_PLAY_FAULTS,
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
ROOT_CASE = '    for case in cases(corpus!("actual-roots")) {'
PLAY_FAULT_ROOTS = {
    "clock-before-first-root-move": "win-knight-and-rook",
    "interrupted-unlimited-root": "win-knight-and-rook",
    "clock-and-interrupted-unlimited-root": "win-knight-and-rook",
    "empty-zero-limit-refusal": "win-knight-and-rook",
    "clock-before-white-reset": "win-knight-and-rook",
    "clock-before-black-reset": "win-knight-and-rook-mirrored",
    "illegal-actual-root-refusal": "win-knight-and-rook",
    "wrong-actual-root-board": "win-knight-and-rook",
    "different-ordered-play": "win-knight-and-rook",
    "wrong-accepted-successor": "win-knight-and-rook",
    "recursive-play-from-ancestor": "win-knight-and-rook",
    "wrong-receiving-position": "win-knight-and-rook",
    "wrong-null-transition": "loss-to-queen-and-rook",
}
PLAY_FAULT_STOPS = {
    "refused-white-board": "equal-to-beta",
    "refused-black-board": "equal-to-beta-mirrored",
    "refused-wrong-ply": "equal-to-beta",
}
FOCUS = {
    "request-before-selection": (
        SEARCH_TEST, ROOT_CASE, ROOT_CASE + """
        if case.field("root") == "win-knight-and-rook" {
            let position = Position::from_fen(case.field("fen")).unwrap();
            let depth_one = root_search(&position, false, 1, NonZeroU8::MIN, u64::MAX)
                .next().unwrap().0.unwrap().nodes;
            let (result, record, trace) =
                root_search(&position, false, 2, NonZeroU8::MIN, depth_one + 6).last().unwrap();
            assert!(result.is_none());
            assert_eq!(record.refusals, 1);
            check_actual_root_trace(&position, &record, &trace, case.field("root"));
        }
        if true { continue; }
""",
    ),
    "recursive-refusal-from-ancestor": (
        SEARCH_TEST, ROOT_CASE, ROOT_CASE + """
        if case.field("root") == "win-knight-and-rook" {
            let position = Position::from_fen(case.field("fen")).unwrap();
            let (_, record, trace) =
                root_search(&position, true, 1, NonZeroU8::MIN, 5).next().unwrap();
            assert_eq!(record.refusals, 1);
            check_actual_root_trace(&position, &record, &trace, case.field("root"));
        }
        if true { continue; }
""",
    ),
    **{
        name: (SEARCH_TEST, ROOT_CASE, ROOT_CASE + f'\n        if case["root"] != "{root}" {{ continue; }}')
        for name, root in PLAY_FAULT_ROOTS.items()
    },
    **{
        name: (
            SEARCH_TEST, STOP_CASE,
            STOP_CASE + f'\n        if case["id"] != "{case}" || case["refused-play"] != "36" {{ continue; }}',
        )
        for name, case in PLAY_FAULT_STOPS.items()
    },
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
    if name == "request-before-selection":
        assert "at charge 6, refused true" in result.stdout, result.stdout
    if result.returncode == 0 or "running 1 test" not in result.stdout or expected not in result.stdout:
        raise ValueError(f"{name}: fault did not reach its intended failure (see logs)")
    if restored.returncode != 0 or "1 passed; 0 failed" not in restored.stdout:
        raise ValueError(f"{name}: the same test did not pass after restoration (see logs)")
    print(f"{name}: {command[-1]} failed at {expected!r}, then passed", flush=True)


def check_unfiltered_play_fault(name, logs, release):
    source, old, replacement, command, expected = NEW_PLAY_FAULTS[name]
    with replace(source, old, replacement):
        wrong = test(command, release)
    restored = test(command, release)
    (logs / f"{name}-unfiltered-fault.log").write_text(wrong.stdout)
    (logs / f"{name}-unfiltered-restored.log").write_text(restored.stdout)
    missing = "equal-to-beta: number of receiving attempts"
    masked = name == "refused-black-board"
    assert wrong.returncode and "running 1 test" in wrong.stdout, wrong.stdout
    assert (missing if masked else expected) in wrong.stdout, wrong.stdout
    assert ("play control:" in wrong.stdout) != masked, wrong.stdout
    if name == "request-before-selection":
        assert "at charge 6, refused false" in wrong.stdout, wrong.stdout
    if name in PLAY_FAULT_STOPS:
        assert restored.returncode and missing in restored.stdout, restored.stdout
    else:
        assert restored.returncode == 0 and "1 passed; 0 failed" in restored.stdout, restored.stdout
    limit = " (retained unfiltered stop suite requires a retry)" if name in PLAY_FAULT_STOPS else ""
    print(f"{name}: unfiltered fault and restoration verified{limit}", flush=True)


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
        if name in NEW_PLAY_FAULTS:
            check_unfiltered_play_fault(name, args.logs, args.release)
    subprocess.run(["python3", str(source_check), "check"], check=True)


if __name__ == "__main__":
    main()
