"""What each row of coverage.tsv has to read and to show, for coverage.py.

Written by hand from the two audits, the source of each test and the retained
tables, by names, limits, forms and plays. It reads neither the map nor its
selections, but one author wrote both. An obligation has its own name within its item. It gives its reader, the rows it
reads of a retained table, and the rows that show it now.
"""

from collections import namedtuple

# reader: the function, or the path below crates/search/tests/staged/, or `none:` and why.
# retained: (table, keys), or None.
# words: what the reader's source says, where rows alone do not tell the obligation from another of its item.
# now: SAME, (table, keys), or None where nothing is staged.
Obligation = namedtuple("Obligation", "reader retained now words", defaults=(None, None, None))
KEPT = "the rows that the reader's filter keeps, by READERS"
WHOLE = "every row of the table"
SAME = "the same rows, laid over where they change"
SAME_NAMES = "one row for each retained row, by its name"
# What names one row of a table. Of any other table it is the first column.
KEYS = {"nodes.tsv": ("id", "node-limit"), "iteration-18/nodes.tsv": ("id", "node-limit"), "forms.tsv": ("id", "form"),
        "repetitions.tsv": ("id", "search"), "refusals.tsv": ("row",), "iteration-19/stops.tsv": ("id", "refused-play"),
        "iteration-19/unreadable.tsv": ("id", "tables"), "iteration-18/mate-commands.tsv": ("id", "command")}


def both(*names):
    """The names and their mirrors."""
    return {name + color for name in names for color in ("", "-mirrored")}


def each(names, others):
    return {f"{name} {other}" for name in names for other in others}


def limits(replies):
    """No limit, and every limit from 0 to one above the replies."""
    return ["none", *range(replies + 2)]


QUESTIONS, MOVES, EFFECTS, BELOW = (f"iteration-19/{name}.tsv" for name in ("questions", "moves", "effects", "below-null"))
STOPS, DELIVERY, UNREADABLE, ROOT_MATES, SESSIONS = (
    f"iteration-19/{name}.tsv" for name in ("stops", "delivery", "unreadable", "root-mates", "sessions"))
CUTOFF, NODES, MATES = "iteration-18/cutoff.tsv", "iteration-18/nodes.tsv", "iteration-18/mate-behind-a-null-move.tsv"
LONG, RESTORED, FAILED, DEPENDENCY = (
    f"crates/search/src/tests/{name}.tsv" for name in ("repeated-across-long", "restored-history", "failed-trial", "legal-dependency"))
WINDOW, SWITCHED = (f"crates/search/tests/staged/search_mode/{name}.tsv" for name in ("null-window", "trial-repetition"))
PERFT = "perft/perft.epd"

DIRECT, REDUCING = "direct_controls_retain_their_attempts_and_effects", "direct_reductions_receive_the_staged_attempts_and_effects"
CHECKS = "discovered_and_castling_checks_receive_the_ordinary_depth"
REFUSED = "refusals_interrupt_the_named_attempt_and_restore_the_position"
ERRORS = "unreadable_table_errors_unwind_the_attempt_and_allow_a_healthy_repeat"
LIMITED = "the_node_limit_refuses_the_staged_play_in_an_actual_search"
DELIVERED = "node_limits_return_the_total_and_deliver_only_the_last_finished_depth"
REPORTED = "selective_node_limits_report_only_the_completed_depth_and_ponder"
COUNTS = "each_reply_counts_once_and_a_refused_reply_stops_the_trial"
KILLERS = "a_trial_ignores_killers_in_both_relevant_slots"
LENGTH = "a_valid_cutoff_event_does_not_excuse_a_wrong_caller_length"
MODES = "changing_a_game_mode_reaches_the_table_used_by_deepening"
REAL = "real_windows_match_frozen_bounds_and_observed_trials"
AFTER = "legal_search_after_a_failed_trial_keeps_the_callers_history"
PLIES = "a_failed_trial_contributes_its_legal_plies_to_the_returned_and_stored_score"
LONGER = "a_failed_trial_keeps_the_longer_legal_dependency_in_the_return_and_table"
MATED = "a_mate_from_a_trial_is_rejected_and_legal_search_continues"
NARROW = "pvs_below_a_trial_uses_the_legal_ply_and_remaining_depth"
SEEDED = "a_trial_refuses_a_matching_score_that_answers_an_ordinary_search"
BOUNDS = "the_reduced_search_receives_both_staged_window_bounds"
RETURN = "the_original_trial_counts_a_return_to_its_switched_position"
SPENT = "staged_node_limits_are_charged_exactly_in_both_modes"
FAULTS_19, MODE_19, README_19, README_18, ACTIVATE_19 = (
    "iteration_19/faults.py", "iteration_19/observe-mode.py", "iteration_19/README.md", "iteration_18/README.md", "iteration_19/activate.py")

# iteration-18/nodes.tsv, and the two families that still play every reply: 8 and 10 of them.
TEN, EIGHT, QUIET = both("ten-replies"), both("eight-king-replies"), both("ten-quiet-replies")
OLD_LIMITS, OLD_REFUSED, OLD_UNLIMITED = each(TEN, limits(10)), each(TEN, range(10)), each(TEN, ["none"])
NEW_LIMITS = "nodes.tsv", each(EIGHT, limits(8)) | each(QUIET, limits(10))
NEW_REFUSED = "nodes.tsv", each(EIGHT, range(8)) | each(QUIET, range(10))
NEW_UNLIMITED = "nodes.tsv", each(EIGHT | QUIET, ["none"])
NEW_ZERO = "nodes.tsv", each(EIGHT | QUIET, [0])
TWO, NO_REPLY = each(both("two-replies"), limits(2)), each(both("no-reply-played"), limits(0))
# The games of repetitions.tsv, and the ways to keep what the null move has to drop.
GAMES = both("king-repeated-across", "king-repeated-across-long")
EARLIER = "repetitions.tsv", each(GAMES, ["keeps-earlier"])
BOTH_KEPT = "repetitions.tsv", each(both("king-repeated-across-long"), ["keeps-earlier-and-switched"])
SHORT = CUTOFF, both("repeated-across")
# Iteration 19's node limits: four roots with five places each. One place refuses another move now.
PLACES = ("reduced-move-itself", "first-play-inside-shorter-attempt", "last-play-inside-shorter-attempt",
          "first-play-inside-full-attempt", "last-play-inside-full-attempt")
ROOK, KNIGHT = "loss-to-queen-and-rook", "avoidable-knight-and-bishop"
LIMITS = {f"{root}-{place}" for root in both(ROOK, KNIGHT) for place in PLACES}
ANOTHER = {f"{KNIGHT}-mirrored-last-play-inside-shorter-attempt"}
# The stops that are not the first of their attempt.
LATER = each(["equal-to-beta", "equal-to-beta-mirrored"], [49]) | {"full-variation-stands 75", "full-variation-stands-mirrored 58"} | \
    each(["confirmed-by-play"], [63, 126]) | each(["confirmed-by-play-mirrored"], [63, 107]) | \
    each(["overturned-by-play"], [188, 220, 273, 298, 349]) | each(["overturned-by-play-mirrored"], [132, 154, 181, 268, 372])
# Where a reader's error ends the question, and where the file is not needed or not opened.
BROKEN, BLESSED = both("full-attempt-meets-the-error", "shorter-attempt-meets-the-error"), both("blessed-loss-knight")
WDL = "broken/wdl-bad-magic", "broken/wdl-truncated"
WHOLE_FILES = "none", "missing KRvKN", "broken/dtz-bad-magic"
ENDS = each(BROKEN, WDL) | each(BLESSED, ["prepared KRBvKR"])
FINISHES = each(BROKEN | BLESSED, WHOLE_FILES) | each(BLESSED, [*WDL, "missing KRBvKR"])


def forms(form):
    return "forms.tsv", each(EIGHT | QUIET, [form])


def kept(reader, table, now=SAME):
    return Obligation(reader, (table, KEPT), now)


def some(reader, table, keys, now=SAME, words=None):
    return Obligation(reader, (table, keys), now, words)


def said(reader, words):
    """An obligation without a table."""
    return Obligation(reader, words=words)


OBLIGATIONS = {
    **{(f"test {number}", name): kept(reader, table) for number, reader in ((1, DIRECT), (2, REDUCING))
       for name, table in (("questions", QUESTIONS), ("effects", EFFECTS), ("moves", MOVES), ("below a null move", BELOW))},
    ("test 3", "questions"): kept(CHECKS, QUESTIONS),
    ("test 3", "fourth moves"): kept(CHECKS, MOVES),
    ("test 4", "stops"): kept(REFUSED, STOPS),
    ("test 4", "questions"): kept(REFUSED, QUESTIONS),
    ("test 4", "origin"): kept(REFUSED, "iteration-19/origin.tsv"),
    ("test 5", "errors"): kept(ERRORS, UNREADABLE),
    ("test 6", "refused plays"): kept(LIMITED, DELIVERY),
    ("test 7", "last depth"): kept(DELIVERED, DELIVERY),
    ("test 8", "last depth"): kept(REPORTED, DELIVERY),
    ("test 8", "mates"): kept(REPORTED, ROOT_MATES),
    ("test 9", "every limit"): kept(COUNTS, NODES),
    ("test 9", "ten replies, new"): some(COUNTS, NODES, OLD_LIMITS, NEW_LIMITS),
    ("test 10", "old questions"): kept(KILLERS, NODES),
    ("test 10", "new questions"): kept(KILLERS, NODES, NEW_UNLIMITED),
    ("test 11", "mode"): said(MODES, "AFTER_NF3"),
    ("test 12", "signature"): said("reports_the_depth_five_signature_within_the_published_bounds", "5_288_577"),
    ("holds 1", "origin"): kept("real_table_origin_and_remembered_returns_have_distinct_retries", "iteration-19/origin.tsv"),
    ("holds 1", "trace"): kept("real_table_origin_and_remembered_returns_have_distinct_retries", "iteration-19/origin-trace.tsv"),
    ("holds 2", "actual roots"): kept(
        "the_actual_root_never_reduces_and_the_exact_mode_never_reduces_below_it", "iteration-19/actual-roots.tsv"),
    ("holds 3", "sessions"): kept("selective_mate_sessions_reach_reductions", SESSIONS),
    ("holds 4", "windows"): kept(REAL, CUTOFF),
    ("holds 4", "longer game"): kept(REAL, LONG),
    ("holds 5", "history"): kept(AFTER, RESTORED),
    ("holds 6", "length"): kept(PLIES, FAILED),
    ("holds 7", "longer length"): kept(LONGER, DEPENDENCY),
    ("holds 8", "mates"): kept(MATED, MATES),
    ("holds 9", "order"): kept(NARROW, CUTOFF),
    ("holds 10", "interrupt"): said("a_mode_change_discards_entries_written_before_an_interrupt", "0..128"),
    ("holds 11", "roots"): kept(SPENT, "iteration-18/mates.tsv"),
    ("holds 11", "limits"): kept(SPENT, "iteration-18/mate-commands.tsv"),
    ("holds 12", "round trip"): said("changing_away_and_back_without_search_keeps_the_warm_table",
                                     "a mode round trip without a search must keep the warm table"),
    ("holds 13", "new game"): said("a_new_game_searches_as_a_fresh_game", "game.new_game()"),
    ("holds 14", "table age"): kept("advances_table_age_once_per_go", PERFT),
    ("holds 15", "totals"): said("reports_totals_from_the_start_of_go_under_the_tables", "ONE_REPLY_TOTALS"),
    ("holds 16", "fork"): said("the_fork_keeps_the_last_finished_depth_under_the_tables", "fork_to_depth_two(Some(20))"),
    ("holds 17", "settings"): said("changing_syzygy_options_clears_the_table_only_when_the_settings_in_use_change", "syzygy_probe_limit = 4"),
    ("holds 18", "time"): said("expiry_after_a_root_move_does_not_report_an_unfinished_depth_under_the_tables", "checks == 42"),
    ("holds 19", "six roots"): kept("bench_counts_match_go_depth_five", PERFT),
    ("holds 20", "process"): said("bench_argument_reports_the_library_signature_and_exits", "bench"),
    ("holds 21", "sessions"): kept("selective_transcripts_prove_mates_and_deliver_legal_variations", SESSIONS),
    ("holds 21", "mates"): kept("selective_transcripts_prove_mates_and_deliver_legal_variations", ROOT_MATES),
    ("holds 22", "options"): said("option_changes_clear_the_real_workers_table_and_same_mode_keeps_it",
                                  "repeating exact mode should keep the table"),
    ("holds 23", "same go"): said("the_same_go_after_ucinewgame_reports_the_same_best_move_and_nodes", "position startpos moves e2e4"),
    ("holds 24", "bare go"): said("bare_go_matches_go_depth_four_with_the_same_elapsed_time", "go depth 4"),
    ("L1", "earlier and switched"): kept(REAL, LONG, BOTH_KEPT),
    ("L2", "earlier, short games"): some(REAL, *SHORT, EARLIER),
    ("L2", "earlier, long games"): kept(REAL, LONG, EARLIER),
    ("L3", "control"): some(REAL, CUTOFF, both("same-without-earlier-positions"), (
        "windows.tsv", both("king-same-without-earlier-positions", "king-same-without-earlier-positions-long"))),
    ("L4", "exact reuse"): said(MODES, "exact reuse control"),
    ("N1", "selective to exact"): said(MODES, "selective to exact must clear"),
    ("N2", "exact to selective"): said(MODES, "exact to selective must clear"),
    ("N2", "selective reuse"): said(MODES, "selective reuse control"),
    ("T1", "refused replies"): some(COUNTS, NODES, OLD_REFUSED, NEW_REFUSED),
    ("T1", "every limit"): some(COUNTS, NODES, OLD_LIMITS, NEW_LIMITS),
    ("T2", "two replies"): some(COUNTS, NODES, TWO),
    ("T2", "no reply"): some(COUNTS, NODES, NO_REPLY),
    ("T2", "limit 0, old"): some(COUNTS, NODES, each(TEN, [0])),
    ("T2", "limit 0, new"): some(COUNTS, NODES, each(TEN, [0]), NEW_ZERO),
    ("E1", "killer of the ply"): kept(KILLERS, NODES, forms("killer-of-the-ply")),
    ("E1", "killer of the next ply"): kept(KILLERS, NODES, forms("killer-of-the-next-ply")),
    ("E2", "event, old"): kept(LENGTH, NODES),
    ("E2", "event, new"): kept(LENGTH, NODES, NEW_UNLIMITED),
    ("E2", "real return"): some(COUNTS, NODES, OLD_UNLIMITED, forms("cutoff-without-length")),
    ("E3", "capture"): kept("a_played_capture_resets_the_callers_length", CUTOFF),
    ("E3", "loaded tables"): kept("loaded_tables_do_not_disable_a_trial_above_the_probe_limit", CUTOFF),
    ("E3", "third occurrence"): kept("repetitions_wholly_below_a_trial_still_draw", CUTOFF),
    ("E3", "second occurrence"): kept("a_second_occurrence_after_root_keeps_its_legal_ply_below_a_trial", CUTOFF),
    ("E3", "seeded score"): kept(SEEDED, CUTOFF),
    ("E3", "checks"): kept(CHECKS, QUESTIONS),
    ("C1", "copy"): said("active_null_move_trial_matches_the_staged_source", "staged/iteration_18/trial.rs"),
    ("C2", "copy"): said("active_search_mode_matches_the_staged_source", "staged/iteration_18/mod.rs"),
    ("C3", "search"): said("active_iteration_19_sources_match_the_staged_sources_after_the_test_marker", "staged/iteration_19/search.rs"),
    ("C3", "deepening"): said("active_limited_delivery_matches_the_staged_source_after_the_test_marker", "staged/iteration_19/delivery.rs"),
    ("C4", "transcripts"): said("crates/fisher/tests/support/scripted_transcripts.rs", "staged/iteration_19/transcripts.rs"),
    ("C5", "paths"): Obligation("none: every test here that has a table"),
    ("C6", "longer games"): said("active_repeated_across_long_matches_the_staged_source", "staged/iteration_18/repeated-across-long.tsv"),
    ("C6", "six returns"): kept(RETURN, SWITCHED),
    ("C6", "windows"): kept(REAL, CUTOFF),
    ("C7", "folders"): said(ACTIVATE_19, "staged sources differ"),
    ("P1", "charge 35"): some(FAULTS_19, STOPS, each(both("equal-to-beta"), [36]), ("refusals.tsv", SAME_NAMES)),
    ("P2", "play 36"): some(FAULTS_19, STOPS, each(both("equal-to-beta"), [36]), ("refusals.tsv", SAME_NAMES)),
    ("P3", "limit 9263"): some(FAULTS_19, DELIVERY, {f"{ROOK}-{PLACES[0]}"}, ("refusals.tsv", SAME_NAMES)),
    ("P4", "limit 9263"): some(MODE_19, DELIVERY, {f"{ROOK}-{PLACES[0]}"}),
    ("P5", "refusal 37"): some(README_19, STOPS, each(both("equal-to-beta"), [37]), ("refusals.tsv", SAME_NAMES)),
    ("P5", "refusal 49"): some(README_19, STOPS, each(both("equal-to-beta"), [49]), ("refusals.tsv", SAME_NAMES)),
    ("P5", "refusal 63"): some(README_19, STOPS, each(both("confirmed-by-play"), [63]), ("refusals.tsv", SAME_NAMES)),
    ("P5", "limit 9265"): some(README_19, DELIVERY, {f"{ROOK}-{place}" for place in PLACES[3:]}, ("refusals.tsv", SAME_NAMES)),
    ("P5", "limit 28948"): some(README_19, DELIVERY, {f"{KNIGHT}-{PLACES[4]}"}, ("refusals.tsv", SAME_NAMES)),
    ("P6", "earlier, short games"): some(README_18, *SHORT, EARLIER),
    ("P6", "earlier, long games"): some(README_18, LONG, both("repeated-across-long"), EARLIER),
    ("P6", "earlier and switched"): some(README_18, LONG, both("repeated-across-long"), BOTH_KEPT),
    ("P6", "killer of the ply"): some(README_18, NODES, OLD_UNLIMITED, forms("killer-of-the-ply")),
    ("P6", "killer of the next ply"): some(README_18, NODES, OLD_UNLIMITED, forms("killer-of-the-next-ply")),
    ("P6", "previous variation"): some(README_18, NODES, OLD_UNLIMITED, NEW_UNLIMITED, "forward the parent's previous variation"),
    ("P6", "entry"): some(README_18, NODES, OLD_UNLIMITED, NEW_UNLIMITED, "including on the seeded killer path"),
    ("P6", "length"): some(README_18, NODES, OLD_UNLIMITED, forms("cutoff-without-length")),
    ("P6", "limit"): some(README_18, NODES, OLD_REFUSED, forms("limit-ignored")),
    ("R1", "wrong forms"): Obligation("none: no test reads it", ("iteration-19/faults.tsv", WHOLE), ("retained-faults.tsv", SAME_NAMES)),
    ("K1", "same request"): some(LIMITED, DELIVERY, LIMITS - ANOTHER, ("refusals.tsv", SAME_NAMES)),
    ("K1", "another request"): some(LIMITED, DELIVERY, ANOTHER, ("refusals.tsv", SAME_NAMES)),
    ("K2", "old limits"): kept(DELIVERED, DELIVERY, ("old-limits.tsv", SAME_NAMES)),
    ("K2", "depth 6"): some(DELIVERED, DELIVERY, {name for name in LIMITS if name.startswith(KNIGHT)}, ("old-limits.tsv", SAME_NAMES)),
    ("K3", "finish"): some(ERRORS, UNREADABLE, FINISHES),
    ("K3", "error"): some(ERRORS, UNREADABLE, ENDS),
    ("K4", "places"): kept(REFUSED, STOPS, ("refusals.tsv", SAME_NAMES)),
    ("K4", "later plays"): some(REFUSED, STOPS, LATER, ("refusals.tsv", SAME_NAMES)),
    ("K5", "seeded score"): kept(SEEDED, CUTOFF),
    ("K5", "window"): kept(BOUNDS, WINDOW),
    ("K5", "window, questions"): kept(BOUNDS, CUTOFF),
    ("K5", "window, other plays"): some(BOUNDS, WINDOW, both("less-3-not-4")),
    ("K5", "switched position"): kept(RETURN, SWITCHED),
    ("K5", "switched position, other plays"): some(RETURN, SWITCHED, both("back-to-the-switched-position")),
    ("K5", "root search"): kept("an_initialized_root_search_reaches_a_selective_trial", PERFT),
    ("K6", "conditions"): kept(REAL, CUTOFF),
    ("K6", "history"): kept(AFTER, RESTORED),
    ("K6", "length"): kept(PLIES, FAILED),
    ("K6", "longer length"): kept(LONGER, DEPENDENCY),
    ("K6", "mates"): kept(MATED, MATES),
    ("K6", "order"): kept(NARROW, CUTOFF),
    ("K6", "counting"): some(COUNTS, NODES, TWO | NO_REPLY),
    ("K6", "clock"): kept("a_trial_that_alters_the_clock_against_a_lone_king_fails", DEPENDENCY),
    ("K6", "previous variation"): Obligation(
        KILLERS, (NODES, KEPT), NEW_UNLIMITED, "The real parent receives a previous variation on every run."),
    ("K7", "trace of iteration 18"): kept("a_trial_that_consults_earlier_positions_across_the_pass_fails", CUTOFF),
    ("K7", "trace of iteration 19"): kept(DIRECT, BELOW, ("repetitions.tsv", EARLIER[1] | BOTH_KEPT[1])),
}
