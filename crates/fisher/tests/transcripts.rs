#[path = "staged/hash.rs"]
mod hash;
#[path = "staged/new_game.rs"]
mod new_game;

#[path = "support/halfmove_clock.rs"]
mod halfmove_clock;
#[path = "support/principal_variation.rs"]
mod principal_variation;
#[path = "support/probing_below_root.rs"]
mod probing_below_root;
#[path = "support/scripted_transcripts.rs"]
mod scripted_transcripts;

#[path = "staged/iteration_18/mod.rs"]
mod transcript_replay;

use std::{
    collections::VecDeque,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use shakmaty::{
    CastlingMode, Chess, Color, EnPassantMode, Move, Position, PositionError, Role, fen::Fen,
    uci::UciMove,
};
use wait_timeout::ChildExt;

const LEGAL_BESTMOVE: &str = "bestmove {legal}";
const HANG_TIMEOUT: Duration = Duration::from_secs(30);

mod bench_agreement {
    use std::{
        io,
        time::{Duration, Instant},
    };

    use super::{Engine, HANG_TIMEOUT, TranscriptIo, search_info};

    // This test took 100 s in hosted coverage. Its bench command alone took
    // 117.5 s in the four-CPU Linux replay at a 0.3-CPU quota, with the other
    // transcripts running. Use the same timeout for bench and each depth-five search.
    const BENCH_SEARCH_TIMEOUT: Duration = Duration::from_secs(300);

    #[test]
    fn bench_counts_match_go_depth_five() -> io::Result<()> {
        let positions: Vec<_> = include_str!("../../../verification/expectations/perft/perft.epd")
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| line.split_once(';').map_or(line, |(fen, _)| fen).trim())
            .collect();
        assert!(!positions.is_empty(), "no bench positions");

        let reports = bench_position_reports()?;
        assert_eq!(reports.len(), positions.len(), "bench position count");
        for (index, (fen, report)) in positions.into_iter().zip(reports).enumerate() {
            let nodes = depth_five_nodes(fen)?;
            assert_eq!(
                report,
                format!("Position {}: {nodes}", index + 1),
                "bench and go depth 5 disagree for {fen}"
            );
        }
        Ok(())
    }

    fn bench_position_reports() -> io::Result<Vec<String>> {
        let mut bench = Engine::start_with_args(&["bench"])?;
        let deadline = Instant::now() + BENCH_SEARCH_TIMEOUT;
        let mut reports = Vec::new();
        while let Some(line) = bench.read_reply(deadline)? {
            if line.starts_with("Position ") {
                reports.push(line);
            }
        }
        bench.wait_for_success(HANG_TIMEOUT)?;
        Ok(reports)
    }

    fn depth_five_nodes(fen: &str) -> io::Result<u64> {
        let mut engine = Engine::start()?;
        engine.send(format!("position fen {fen}\ngo depth 5\n").as_bytes())?;
        let deadline = Instant::now() + BENCH_SEARCH_TIMEOUT;
        let mut nodes = None;
        while let Some(line) = engine.read_reply(deadline)? {
            if line.starts_with("bestmove ") {
                engine.send(b"quit\n")?;
                engine.wait_for_success(HANG_TIMEOUT)?;
                return nodes
                    .ok_or_else(|| io::Error::other(format!("missing depth-5 info for {fen}")));
            }
            if let Some(info) = search_info(&line)
                && info.depth == "5"
            {
                assert!(nodes.is_none(), "extra depth-5 info for {fen}: {line}");
                nodes = Some(info.nodes.parse().map_err(io::Error::other)?);
            }
        }
        Err(io::Error::other(format!("missing bestmove for {fen}")))
    }
}

mod transcript_documents {
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs, io,
        path::{Path, PathBuf},
    };

    use super::{Engine, HANG_TIMEOUT, run_transcript, run_transcript_with_observer, search_info};

    // Each registration supplies both the test's session name and the coverage check.
    macro_rules! register_transcripts {
        ($($play:ident { $($test:ident => $name:literal $(and $other:literal)?,)+ })+) => {
            const PLAYED_TRANSCRIPTS: &[&str] = &[$($($name, $($other,)?)+)+];

            $($(
                #[test]
                fn $test() -> io::Result<()> {
                    $play($name $(, $other)?)
                }
            )+)+
        };
    }

    register_transcripts! {
        play_transcript {
            selective_search_accepted_values => "iteration-18/option-sessions/accepted-values",
            selective_search_default_after_value => "iteration-18/option-sessions/default-after-value",
            selective_search_during_search => "iteration-18/option-sessions/during-search",
            selective_search_empty_value => "iteration-18/option-sessions/empty-value",
            selective_search_kept_across_new_game_and_hash => "iteration-18/option-sessions/kept-across-new-game-and-hash",
            selective_search_lowercase_name => "iteration-18/option-sessions/lowercase-name",
            selective_search_no_value => "iteration-18/option-sessions/no-value",
            selective_search_not_a_word => "iteration-18/option-sessions/not-a-word",
            selective_search_number => "iteration-18/option-sessions/number",
            selective_search_two_values => "iteration-18/option-sessions/two-values",
        }
        play_transcript {
            go_mate_stops_mating => "go-mate/sessions/stops-mating",
            go_mate_stops_mated => "go-mate/sessions/stops-mated",
            go_mate_beyond_limit => "go-mate/sessions/beyond-limit",
            go_mate_mate_zero => "go-mate/sessions/mate-zero",
            go_mate_interrupted_depth => "go-mate/sessions/interrupted-depth",
            go_mate_go_infinite_mate => "go-mate/sessions/go-infinite-mate",
            searchmoves_eligible_root_moves => "searchmoves/sessions/eligible-root-moves",
            searchmoves_held_move => "searchmoves/sessions/held-move",
            searchmoves_multipv => "searchmoves/sessions/multipv",
            searchmoves_one_eligible_move => "searchmoves/sessions/one-eligible-move",
            searchmoves_remembered_move => "searchmoves/sessions/remembered-move",
            searchmoves_restricted_best => "searchmoves/sessions/restricted-best",
            searchmoves_first => "searchmoves/sessions/searchmoves-first",
            searchmoves_syzygy_fallback => "searchmoves/sessions/syzygy-fallback",
            searchmoves_syzygy_ranking => "searchmoves/sessions/syzygy-ranking",
            syzygy_options_accepted_values => "syzygy/sessions/options/accepted-values",
            syzygy_options_during_search_limit => "syzygy/sessions/options/during-search-limit",
            syzygy_options_during_search_probe_depth => "syzygy/sessions/options/during-search-probe-depth",
            syzygy_options_during_search => "syzygy/sessions/options/during-search",
            syzygy_options_fifty_moves_rule_off => "syzygy/sessions/options/fifty-moves-rule-off",
            syzygy_options_limit_0_ranked_root => "syzygy/sessions/options/limit-0-ranked-root",
            syzygy_options_limit_0 => "syzygy/sessions/options/limit-0",
            syzygy_options_limit_3_ranked_root => "syzygy/sessions/options/limit-3-ranked-root",
            syzygy_options_limit_3 => "syzygy/sessions/options/limit-3",
            syzygy_options_limit_above_maximum => "syzygy/sessions/options/limit-above-maximum",
            syzygy_options_limit_empty_value => "syzygy/sessions/options/limit-empty-value",
            syzygy_options_limit_negative => "syzygy/sessions/options/limit-negative",
            syzygy_options_limit_two_values => "syzygy/sessions/options/limit-two-values",
            syzygy_options_probe_depth_2_limit_above => "syzygy/sessions/options/probe-depth-2-limit-above",
            syzygy_options_probe_depth_2 => "syzygy/sessions/options/probe-depth-2",
            syzygy_options_probe_depth_3_fewer_pieces => "syzygy/sessions/options/probe-depth-3-fewer-pieces",
            syzygy_options_probe_depth_above_maximum => "syzygy/sessions/options/probe-depth-above-maximum",
            syzygy_options_probe_depth_fraction => "syzygy/sessions/options/probe-depth-fraction",
            syzygy_options_probe_depth_lowercase_name => "syzygy/sessions/options/probe-depth-lowercase-name",
            syzygy_options_probe_depth_no_value => "syzygy/sessions/options/probe-depth-no-value",
            syzygy_options_probe_depth_not_a_number => "syzygy/sessions/options/probe-depth-not-a-number",
            syzygy_options_probe_depth_zero => "syzygy/sessions/options/probe-depth-zero",
            syzygy_options_rule_no_value => "syzygy/sessions/options/rule-no-value",
            syzygy_options_rule_not_a_word => "syzygy/sessions/options/rule-not-a-word",
            syzygy_options_rule_number => "syzygy/sessions/options/rule-number",
            draws_opening_4_moves => "draws/sessions/opening-4-moves",
            draws_opening_4_fen => "draws/sessions/opening-4-fen",
            draws_fifty_moves => "draws/sessions/fifty-moves",
            draws_insufficient_material => "draws/sessions/insufficient-material",
            fen_pilot_field_counts => "fen-pilot/sessions/field-counts",
            fen_pilot_move_letter_case => "fen-pilot/sessions/move-letter-case",
            handshake => "multipv/sessions/handshake",
            hash_accepted_values => "hash/sessions/accepted-values",
            hash_during_search => "hash/sessions/during-search",
            hash_zero => "hash/sessions/zero",
            hash_above_maximum => "hash/sessions/above-maximum",
            hash_beyond_u64 => "hash/sessions/beyond-u64",
            hash_negative => "hash/sessions/negative",
            hash_not_a_number => "hash/sessions/not-a-number",
            hash_fraction => "hash/sessions/fraction",
            hash_two_values => "hash/sessions/two-values",
            hash_empty_value => "hash/sessions/empty-value",
            hash_no_value => "hash/sessions/no-value",
            hash_lowercase_name => "hash/sessions/lowercase-name",
            multipv_settings => "multipv/sessions/settings",
            multipv_option_values => "multipv/sessions/option-values",
            multipv_retained_setting => "multipv/sessions/retained-setting",
            multipv_root_move_count => "multipv/sessions/root-move-count",
            multipv_finished_depths => "multipv/sessions/finished-depths",
            multipv_setoption_during_search => "multipv/sessions/setoption-during-search",
            setoption_any_word => "uci/sessions/setoption-name/any-word",
            setoption_missing_name_word => "uci/sessions/setoption-name/missing-name-word",
            setoption_no_break_space_name => "uci/sessions/setoption-name/no-break-space-name",
            setoption_value_in_name_position => "uci/sessions/setoption-name/value-in-name-position",
            unknown_input => "uci/sessions/unknown-input",
            ignored_commands => "uci/sessions/ignored-commands",
            quit => "uci/sessions/quit",
            end_of_input => "uci/sessions/end-of-input",
            startpos => "uci/sessions/startpos",
            new_game => "uci/sessions/new-game",
            position_moves => "uci/sessions/position-moves",
            position_fen_four_fields => "uci-short-fen/sessions/position-fen-four-fields",
            position_fen_five_fields => "uci-short-fen/sessions/position-fen-five-fields",
            kingside_k => "uci/sessions/castling-letters/kingside-k",
            kingside_kk => "uci/sessions/castling-letters/kingside-kk",
            kingside_h => "uci/sessions/castling-letters/kingside-h",
            promoted_marker => "uci/sessions/fen-boards/promoted-marker",
            nine_pawns => "uci/sessions/fen-boards/nine-pawns",
            excess_material_white => "uci/sessions/fen-boards/excess-material-white",
            excess_material_black => "uci/sessions/fen-boards/excess-material-black",
            go_parameters => "uci/sessions/go-parameters",
            go_depth => "uci-depth-and-nodes/sessions/go-depth",
            startpos_depth_two => "uci-depth-and-nodes/sessions/startpos-depth-2",
            selective_depth => "past-the-horizon/sessions/selective-depth",
            go_nodes => "uci-depth-and-nodes/sessions/go-nodes",
            mate_past_the_horizon => "past-the-horizon/sessions/mate-past-the-horizon",
            go_movetime => "uci-go-movetime/sessions/go-movetime",
            go_nodes_movetime => "uci-go-movetime/sessions/go-nodes-movetime",
            go_white_clock_exhausted => "uci-go-clocks/sessions/go-white-clock-exhausted",
            go_black_clock_exhausted => "uci-go-clocks/sessions/go-black-clock-exhausted",
            go_healthy_clock => "uci-go-clocks/sessions/go-healthy-clock",
            go_clock_terminal => "uci-go-clocks/sessions/go-clock-terminal",
            quit_while_deepening => "uci/sessions/quit-while-deepening",
            end_of_input_while_deepening => "uci/sessions/end-of-input-while-deepening",
            terminal_positions => "uci/sessions/terminal-positions",
            halfmove_clock => "uci/sessions/halfmove-clock",
            whitespace_no_break_space_command => "uci/sessions/whitespace/no-break-space-command",
            whitespace_tab_command => "uci/sessions/whitespace/tab-command",
            whitespace_tab_then_isready => "uci/sessions/whitespace/tab-then-isready",
            whitespace_vertical_tab_command => "uci/sessions/whitespace/vertical-tab-command",
            whitespace_vertical_tab_then_isready => "uci/sessions/whitespace/vertical-tab-then-isready",
            whitespace_no_break_space_in_fen => "uci/sessions/whitespace/no-break-space-in-fen",
            rejected_position => "uci/sessions/rejected-position",
            rejected_position_opposite_check => "uci/sessions/rejected-position-opposite-check",
            go_infinite => "uci/sessions/go-infinite",
            go_infinite_terminal => "uci/sessions/go-infinite-terminal",
            quit_while_held => "uci/sessions/quit-while-held",
            end_of_input_while_held => "uci/sessions/end-of-input-while-held",
            go_then_quit => "uci/sessions/go-then-quit",
            go_then_end_of_input => "uci/sessions/go-then-end-of-input",
            stop_position_go => "uci/sessions/stop-position-go",
            mate_in_one => "uci/sessions/mate-in-one",
            material_zero => "uci/sessions/material-zero",
            ponder_end_of_input_while_deepening => "pondering/sessions/end-of-input-while-deepening",
            ponder_end_of_input_while_held => "pondering/sessions/end-of-input-while-held",
            ponder_infinite => "pondering/sessions/infinite",
            ponder_limit_held => "pondering/sessions/limit-held",
            ponder_ponderhit_ignored => "pondering/sessions/ponderhit-ignored",
            ponder_quit_while_deepening => "pondering/sessions/quit-while-deepening",
            ponder_quit_while_held => "pondering/sessions/quit-while-held",
            ponder_rejected => "pondering/sessions/rejected",
            ponder_terminal => "pondering/sessions/terminal",
            ponder_wrong_guess => "pondering/sessions/wrong-guess",
            pondering_depths => "pondering/sessions/depths",
            pondering_no_ponder_move => "pondering/sessions/no-ponder-move",
            pondering_held_move => "pondering/sessions/held-move",
            pondering_multipv => "pondering/sessions/multipv",
            ponder_option_values => "pondering/sessions/option-values",
            ponder_option_line_after_value => "pondering/sessions/option-line-after-value",
            ponder_option_during_search => "pondering/sessions/during-search",
            syzygy_during_search => "syzygy/sessions/during-search",
            syzygy_empty => "syzygy/sessions/empty",
            syzygy_empty_directory => "syzygy/sessions/empty-directory",
            syzygy_found_files => "syzygy/sessions/found-files",
            syzygy_missing_directory => "syzygy/sessions/missing-directory",
            syzygy_no_value => "syzygy/sessions/no-value",
            syzygy_search_castling_right_kept_no_path => "syzygy/sessions/search/castling-right-kept-no-path",
            syzygy_search_drawn_capture_no_path => "syzygy/sessions/search/drawn-capture-no-path",
            syzygy_search_lost_capture_no_path => "syzygy/sessions/search/lost-capture-no-path",
            syzygy_search_won_capture_castling_no_path => "syzygy/sessions/search/won-capture-castling-no-path",
            syzygy_search_won_capture_mate_no_path => "syzygy/sessions/search/won-capture-mate-no-path",
            syzygy_search_won_capture_no_path => "syzygy/sessions/search/won-capture-no-path",
            syzygy_tbhits => "syzygy/sessions/tbhits",
        }
        play_colon_separated_transcript {
            searchmoves_syzygy_excluded_broken_table => "searchmoves/sessions/syzygy-excluded-broken-table",
            searchmoves_syzygy_partial_coverage => "searchmoves/sessions/syzygy-partial-coverage",
            syzygy_options_blessed_capture_rule_off => "syzygy/sessions/options/blessed-capture-rule-off",
            syzygy_options_blessed_capture => "syzygy/sessions/options/blessed-capture",
            syzygy_options_blessed_root_rule_off => "syzygy/sessions/options/blessed-root-rule-off",
            syzygy_options_blessed_root => "syzygy/sessions/options/blessed-root",
            syzygy_options_cursed_capture_rule_off => "syzygy/sessions/options/cursed-capture-rule-off",
            syzygy_options_cursed_capture => "syzygy/sessions/options/cursed-capture",
            syzygy_options_cursed_root_clock_99_rule_off => "syzygy/sessions/options/cursed-root-clock-99-rule-off",
            syzygy_options_cursed_root_clock_99_wdl_only_rule_off => "syzygy/sessions/options/cursed-root-clock-99-wdl-only-rule-off",
            syzygy_options_cursed_root_clock_99_wdl_only => "syzygy/sessions/options/cursed-root-clock-99-wdl-only",
            syzygy_options_cursed_root_clock_99 => "syzygy/sessions/options/cursed-root-clock-99",
            syzygy_options_cursed_root_rule_off => "syzygy/sessions/options/cursed-root-rule-off",
            syzygy_options_cursed_root_wdl_only_rule_off => "syzygy/sessions/options/cursed-root-wdl-only-rule-off",
            syzygy_options_cursed_root_wdl_only => "syzygy/sessions/options/cursed-root-wdl-only",
            syzygy_options_cursed_root => "syzygy/sessions/options/cursed-root",
            syzygy_options_during_search_rule => "syzygy/sessions/options/during-search-rule",
            syzygy_one_missing_directory => "syzygy/sessions/one-missing-directory",
            syzygy_two_directories => "syzygy/sessions/two-directories",
            syzygy_whitespace => "syzygy/sessions/whitespace",
        }
        compare_best_moves {
            equal_scores => "uci/sessions/equal-scores",
        }
        compare_tied_searchmoves {
            searchmoves_tied_list_order => "searchmoves/sessions/tied-list-order",
        }
        compare_pondering_searches {
            pondering_changes_no_score => "pondering/sessions/scores-go" and "pondering/sessions/scores-ponder",
        }
        compare_responses {
            syzygy_options_defaults_castling_right_kept => "syzygy/sessions/search/castling-right-kept" and "syzygy/sessions/options/defaults/castling-right-kept",
            syzygy_options_defaults_drawn_capture => "syzygy/sessions/search/drawn-capture" and "syzygy/sessions/options/defaults/drawn-capture",
            syzygy_options_defaults_lost_capture => "syzygy/sessions/search/lost-capture" and "syzygy/sessions/options/defaults/lost-capture",
            syzygy_options_defaults_won_capture_castling => "syzygy/sessions/search/won-capture-castling" and "syzygy/sessions/options/defaults/won-capture-castling",
            syzygy_options_defaults_won_capture_mate => "syzygy/sessions/search/won-capture-mate" and "syzygy/sessions/options/defaults/won-capture-mate",
            syzygy_options_defaults_won_capture => "syzygy/sessions/search/won-capture" and "syzygy/sessions/options/defaults/won-capture",
            ponder_option_changes_nothing => "pondering/sessions/unchanged-true" and "pondering/sessions/unchanged-false",
        }
    }

    // Add future staged documents here with the ticket that will activate them.
    const STAGED_TRANSCRIPTS: &[(&str, &str)] = &[];

    #[test]
    fn every_transcript_is_played_or_staged() -> io::Result<()> {
        let documents = documented_transcript_paths()?;
        let played = registered_transcript_paths();
        let option_sessions: BTreeSet<_> = PLAYED_TRANSCRIPTS
            .iter()
            .filter(|name| name.starts_with("iteration-18/option-sessions/"))
            .map(|name| transcript_path(name))
            .collect();
        super::transcript_replay::verify_classes(
            &expectations_directory(),
            &played.difference(&option_sessions).cloned().collect(),
        )?;
        let staged: BTreeMap<_, _> = STAGED_TRANSCRIPTS
            .iter()
            .map(|(name, ticket)| (transcript_path(name), ticket))
            .collect();

        for path in &played {
            assert!(
                documents.contains(path),
                "{} is registered for playback but missing from verification/expectations/. Restore the document or remove its playback registration.",
                path.display()
            );
        }
        for (path, ticket) in &staged {
            assert!(
                documents.contains(path),
                "{} is staged for {ticket} but missing from verification/expectations/. Restore the document or remove its staged entry.",
                path.display()
            );
            assert!(
                !played.contains(path),
                "{} is both registered for playback and staged for {ticket}. Remove its staged entry.",
                path.display()
            );
        }
        for path in documents.difference(&played) {
            assert!(
                staged.contains_key(path),
                "{} has no playback registration or staged entry. Add its test to register_transcripts! or, if the expectation marks it staged, list it with its activation ticket.",
                path.display()
            );
        }
        Ok(())
    }

    #[test]
    fn the_active_handshake_retains_the_historical_hash_transcript() -> io::Result<()> {
        let historical = read_transcript("hash/handshake")?;
        let active = read_transcript("multipv/sessions/handshake")?;
        let records = |document: &str| {
            document
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let mut active_records = records(&active);
        active_records.retain(|line| {
            !line.starts_with("< option name Ponder ")
                && !line.starts_with("< option name Syzygy")
                && !line.starts_with("< option name SelectiveSearch ")
        });
        assert_eq!(active_records, records(&historical));
        play_transcript("multipv/sessions/handshake")
    }

    fn registered_transcript_paths() -> BTreeSet<PathBuf> {
        let mut played = BTreeSet::new();
        for name in PLAYED_TRANSCRIPTS {
            assert!(
                played.insert(transcript_path(name)),
                "{name}.uci is registered for playback more than once. Keep a single playback registration."
            );
        }
        played
    }

    fn documented_transcript_paths() -> io::Result<BTreeSet<PathBuf>> {
        let mut documents = BTreeSet::new();
        let root = expectations_directory();
        for feature in fs::read_dir(&root)? {
            let feature = feature?;
            let kind = feature.file_type()?;
            if kind.is_file() {
                continue;
            }
            let directory = PathBuf::from(feature.file_name()).join("sessions");
            match fs::symlink_metadata(root.join(&directory)) {
                Ok(metadata) => {
                    assert!(
                        kind.is_dir() && metadata.is_dir(),
                        "{} is not a session directory",
                        directory.display()
                    );
                    collect_transcript_paths(&root, &directory, &mut documents)?;
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        collect_transcript_paths(
            &root,
            Path::new("iteration-18/option-sessions"),
            &mut documents,
        )?;
        Ok(documents)
    }

    fn collect_transcript_paths(
        root: &Path,
        directory: &Path,
        documents: &mut BTreeSet<PathBuf>,
    ) -> io::Result<()> {
        let mut entries = fs::read_dir(root.join(directory))?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let kind = entry.file_type()?;
            let path = directory.join(entry.file_name());
            assert!(
                !kind.is_symlink(),
                "{} is a symbolic link. Replace it with the document itself or a directory containing the documents.",
                path.display()
            );
            if kind.is_dir() {
                collect_transcript_paths(root, &path, documents)?;
            } else if kind.is_file() && is_transcript_path(&path) {
                documents.insert(path);
            }
        }
        Ok(())
    }

    fn is_transcript_path(path: &Path) -> bool {
        // Only lowercase .uci names are transcript documents. Ignore other
        // extensions (such as .md for README notes), but reject case variants of .uci.
        let Some(extension) = path.extension() else {
            return false;
        };
        if !extension.eq_ignore_ascii_case("uci") {
            return false;
        }
        assert!(
            extension == "uci",
            "{} has a non-lowercase UCI extension. Rename it to use .uci.",
            path.display()
        );
        true
    }

    fn expectations_directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/expectations")
    }

    fn transcript_path(name: &str) -> PathBuf {
        PathBuf::from(format!("{name}.uci"))
    }

    fn compare_best_moves(name: &str) -> io::Result<()> {
        let first = collect_legal_best_moves(name)?;
        let second = collect_legal_best_moves(name)?;
        assert_eq!(first.len(), 1);
        assert_eq!(first, second);
        Ok(())
    }

    fn compare_tied_searchmoves(name: &str) -> io::Result<()> {
        let moves = collect_legal_best_moves(name)?;
        let [first, second] = moves.as_slice() else {
            return Err(io::Error::other(
                "expected two best moves from the tied searches",
            ));
        };
        assert_eq!(first, second, "tied searches answered different best moves");
        Ok(())
    }

    fn play_transcript(name: &str) -> io::Result<()> {
        collect_legal_best_moves(name).map(drop)
    }

    fn play_colon_separated_transcript(name: &str) -> io::Result<()> {
        // These records send literal colon-separated paths. Windows uses semicolons.
        if cfg!(windows) {
            return Ok(());
        }
        play_transcript(name)
    }

    fn collect_legal_best_moves(name: &str) -> io::Result<Vec<String>> {
        let transcript = read_transcript(name)?;
        let mut moves = run_transcript(name, &transcript, HANG_TIMEOUT, Engine::start)?;
        super::transcript_replay::comparison_input(name, &mut moves);
        Ok(moves)
    }

    fn read_transcript(name: &str) -> io::Result<String> {
        super::transcript_replay::selected_document(
            &expectations_directory(),
            &transcript_path(name),
            SELECTIVE_OPTION_ACTIVE,
        )
    }

    const SELECTIVE_OPTION_ACTIVE: bool = true;

    #[test]
    fn exact_documents_also_run_at_the_default() -> io::Result<()> {
        super::transcript_replay::structural_sessions(&expectations_directory())
    }

    fn compare_responses(first: &str, second: &str) -> io::Result<()> {
        assert_eq!(
            collect_responses(first)?,
            collect_responses(second)?,
            "{first} and {second} sent different responses"
        );
        Ok(())
    }

    fn compare_pondering_searches(first: &str, second: &str) -> io::Result<()> {
        let searched = |name| {
            let replies = collect_responses(name)?;
            Ok::<_, io::Error>(
                replies
                    .into_iter()
                    .filter(|line| line.starts_with("info depth ") || line.starts_with("bestmove "))
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(searched(first)?, searched(second)?);
        Ok(())
    }

    #[test]
    fn draws_opening_4_fen_replaces_earlier_positions() -> io::Result<()> {
        let moves = read_transcript("draws/sessions/opening-4-moves")?;
        let fen = read_transcript("draws/sessions/opening-4-fen")?;
        let first = moves
            .strip_suffix("> quit\n! exit\n")
            .ok_or_else(|| io::Error::other("opening-4-moves must end with quit and exit"))?;
        let (_, second) = fen
            .split_once("\n> position ")
            .ok_or_else(|| io::Error::other("opening-4-fen must set the position"))?;
        let with_position_replaced = format!("{first}> position {second}");

        let reused = transcript_responses(
            "draws/sessions/opening-4-replace-position",
            &with_position_replaced,
        )?;
        let fresh = transcript_responses("draws/sessions/opening-4-fen", &fen)?;
        // The reused session was already set to exact search before its first
        // go. Compare the original replies after the fresh session's prefix.
        let [ready, fresh @ ..] = fresh.as_slice() else {
            return Err(io::Error::other("missing exact-search readiness reply"));
        };
        assert_eq!(ready, "readyok");
        let fresh = fresh.to_vec();
        // The second search can use entries from the first search's table,
        // changing the number of nodes and deepest ply reached.
        let without_search_counts = |mut replies: Vec<String>| {
            for reply in &mut replies {
                if let Some(info) = search_info(reply) {
                    let seldepth = info.full.and_then(|full| full.seldepth);
                    let mut normalized =
                        reply.replacen(&format!(" nodes {} ", info.nodes), " nodes {nodes} ", 1);
                    if let Some(seldepth) = seldepth {
                        normalized = normalized.replacen(
                            &format!(" seldepth {seldepth} "),
                            " seldepth {seldepth} ",
                            1,
                        );
                    }
                    *reply = normalized;
                }
            }
            replies
        };
        assert!(
            without_search_counts(reused).ends_with(&without_search_counts(fresh)),
            "the second search differs from a fresh process given the FEN alone"
        );
        Ok(())
    }

    fn collect_responses(name: &str) -> io::Result<Vec<String>> {
        let transcript = read_transcript(name)?;
        transcript_responses(name, &transcript)
    }

    fn transcript_responses(name: &str, transcript: &str) -> io::Result<Vec<String>> {
        let mut responses = Vec::new();
        run_transcript_with_observer(name, transcript, HANG_TIMEOUT, Engine::start, |reply| {
            let reply = search_info(reply).and_then(|info| info.full).map_or_else(
                || reply.to_owned(),
                |info| {
                    let hits = info
                        .tbhits
                        .map_or_else(String::new, |hits| format!(" tbhits {hits}"));
                    reply.replacen(
                        &format!(" nps {}{hits} time {} ", info.nps, info.time),
                        &format!(" nps {{nps}}{hits} time {{time}} "),
                        1,
                    )
                },
            );
            responses.push(reply);
        })?;
        super::transcript_replay::comparison_input(name, &mut responses);
        Ok(responses)
    }

    #[test]
    fn all_ten_registered_comparisons_reject_a_difference_after_playback() -> io::Result<()> {
        super::transcript_replay::reject_comparison_fault(
            "uci/sessions/equal-scores",
            1,
            equal_scores,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "searchmoves/sessions/tied-list-order",
            0,
            searchmoves_tied_list_order,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "pondering/sessions/scores-ponder",
            0,
            pondering_changes_no_score,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "syzygy/sessions/options/defaults/castling-right-kept",
            0,
            syzygy_options_defaults_castling_right_kept,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "syzygy/sessions/options/defaults/drawn-capture",
            0,
            syzygy_options_defaults_drawn_capture,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "syzygy/sessions/options/defaults/lost-capture",
            0,
            syzygy_options_defaults_lost_capture,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "syzygy/sessions/options/defaults/won-capture-castling",
            0,
            syzygy_options_defaults_won_capture_castling,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "syzygy/sessions/options/defaults/won-capture-mate",
            0,
            syzygy_options_defaults_won_capture_mate,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "syzygy/sessions/options/defaults/won-capture",
            0,
            syzygy_options_defaults_won_capture,
        )?;
        super::transcript_replay::reject_comparison_fault(
            "pondering/sessions/unchanged-false",
            0,
            ponder_option_changes_nothing,
        )?;
        Ok(())
    }
}

fn run_transcript<I: TranscriptIo>(
    name: &str,
    transcript: &str,
    timeout: Duration,
    start: impl FnOnce() -> io::Result<I>,
) -> io::Result<Vec<String>> {
    run_transcript_with_observer(name, transcript, timeout, start, |_| {})
}

fn run_transcript_with_observer<I: TranscriptIo>(
    name: &str,
    transcript: &str,
    timeout: Duration,
    start: impl FnOnce() -> io::Result<I>,
    observe_reply: impl FnMut(&str),
) -> io::Result<Vec<String>> {
    let records = load_transcript(name, transcript)?;
    Session::new(start()?, timeout).play(name, records, observe_reply)
}

enum Delimiter<'a> {
    Reply(&'a str),
    Exit,
    /// `! fail`: fisher closes its output and ends with a non-zero status.
    Fail,
}

impl<'a> Delimiter<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        match line {
            "! exit" => Some(Self::Exit),
            "! fail" => Some(Self::Fail),
            _ => line.strip_prefix("< ").map(Self::Reply),
        }
    }
}

enum Record<'a> {
    Send(Vec<u8>),
    CloseInput,
    Observe(Option<SearchInfo<'a>>, Delimiter<'a>),
}

fn record_error(name: &str, index: usize, error: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("{name}.uci:{}: {error}", index + 1))
}

fn load_transcript<'a>(name: &str, transcript: &'a str) -> io::Result<Vec<(usize, Record<'a>)>> {
    let mut lines = transcript
        .lines()
        .enumerate()
        .filter(|&(_, line)| !line.is_empty() && !line.starts_with('#'));
    let mut records = Vec::new();
    while let Some((index, line)) = lines.next() {
        let error = |message: &str| record_error(name, index, message);
        let record = if let Some(pattern) = line.strip_prefix("<* ") {
            let pattern = search_info(pattern)
                .filter(|info| info.valid(true))
                .ok_or_else(|| error("invalid repeated searched info pattern"))?;
            let delimiter = lines
                .next()
                .and_then(|(_, line)| Delimiter::parse(line))
                .ok_or_else(|| {
                    error("repeated searched info requires a reply, ! exit or ! fail")
                })?;
            Record::Observe(Some(pattern), delimiter)
        } else if let Some(delimiter) = Delimiter::parse(line) {
            Record::Observe(None, delimiter)
        } else if let Some((command, ending)) = line
            .strip_prefix("> ")
            .map(|command| (command, b'\n'))
            .or_else(|| line.strip_prefix(">CR ").map(|command| (command, b'\r')))
        {
            let mut command =
                decode_command(command).map_err(|error| record_error(name, index, error))?;
            command.push(ending);
            Record::Send(command)
        } else if line == "! eof" {
            Record::CloseInput
        } else {
            return Err(record_error(
                name,
                index,
                format!("unknown record {line:?}"),
            ));
        };
        let exit = match record {
            Record::Observe(_, Delimiter::Exit) => Some("! exit"),
            Record::Observe(_, Delimiter::Fail) => Some("! fail"),
            Record::Send(_) | Record::CloseInput | Record::Observe(_, Delimiter::Reply(_)) => None,
        };
        records.push((index, record));
        if let Some(exit) = exit {
            return match lines.next() {
                Some((index, _)) => Err(record_error(name, index, format!("record after {exit}"))),
                None => Ok(records),
            };
        }
    }
    Err(io::Error::other(format!(
        "{name}.uci: missing ! exit or ! fail"
    )))
}

fn decode_command(command: &str) -> io::Result<Vec<u8>> {
    let mut decoded = Vec::with_capacity(command.len());
    let mut bytes = command.bytes();
    while let Some(byte) = bytes.next() {
        decoded.push(if byte == b'\\' {
            match bytes.next() {
                Some(b't') => b'\t',
                Some(b'r') => b'\r',
                Some(b'\\') => b'\\',
                Some(b'x') => {
                    let high = decode_hex_digit(bytes.next())?;
                    let low = decode_hex_digit(bytes.next())?;
                    high * 16 + low
                }
                other => {
                    return Err(io::Error::other(format!(
                        "invalid escape {:?}",
                        other.map(char::from)
                    )));
                }
            }
        } else {
            byte
        });
    }
    Ok(decoded)
}

fn decode_hex_digit(byte: Option<u8>) -> io::Result<u8> {
    match byte {
        Some(byte @ b'0'..=b'9') => Ok(byte - b'0'),
        Some(byte @ b'a'..=b'f') => Ok(byte - b'a' + 10),
        Some(byte @ b'A'..=b'F') => Ok(byte - b'A' + 10),
        _ => Err(io::Error::other("invalid hex escape")),
    }
}

fn reference_command<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Option<&'a str> {
    tokens.find(|&token| {
        matches!(
            token,
            "uci"
                | "isready"
                | "ucinewgame"
                | "position"
                | "go"
                | "quit"
                | "stop"
                | "setoption"
                | "debug"
                | "ponderhit"
                | "register"
        )
    })
}

fn command_tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|ch: char| ch.is_ascii_whitespace() || ch == '\x0b')
        .filter(|token| !token.is_empty())
}

/// A position as fisher holds it. shakmaty keeps the move counters as `u32`
/// and fisher as `u64`, so the runner keeps fisher's counters itself.
#[derive(Clone)]
struct Tracked {
    chess: Chess,
    halfmove: u64,
    fullmove: u64,
    /// The positions the moves of the `position` command passed through,
    /// oldest first, this one excluded: the earlier positions of fisher-r6y
    /// D118, which the replay of a principal variation counts.
    earlier: Vec<Chess>,
}

impl Tracked {
    const STARTING: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    /// Sets up a six-field FEN by fisher's rules.
    fn from_fen(fen: &str) -> Result<Self, String> {
        let (halfmove, fullmove) =
            check_fen_text(fen).map_err(|error| format!("invalid FEN {fen:?}: {error}"))?;
        let parsed = fen
            .parse::<Fen>()
            .map_err(|error| format!("invalid FEN {fen:?}: {error}"))?;
        for color in Color::ALL {
            let material = parsed.as_setup().board.material_side(color);
            if material.pawn > 8 {
                return Err(format!(
                    "invalid FEN {fen:?}: a color cannot have more than eight pawns"
                ));
            }
            let extra = material.queen.saturating_sub(1)
                + material.rook.saturating_sub(2)
                + material.knight.saturating_sub(2)
                + material.bishop.saturating_sub(2);
            if extra > 8 - material.pawn {
                return Err(format!(
                    "invalid FEN {fen:?}: a position cannot have excess material"
                ));
            }
        }
        // Stockfish's limit counts bishops together, regardless of their squares.
        let chess = parsed
            .into_position(CastlingMode::Standard)
            .or_else(PositionError::ignore_too_much_material)
            .or_else(PositionError::ignore_impossible_check)
            .map_err(|error| format!("invalid position {fen:?}: {error}"))?;
        Ok(Self {
            chess,
            halfmove,
            fullmove,
            earlier: Vec::new(),
        })
    }

    /// The FEN of the position with fisher's counters, and an en passant
    /// square only when a capture there is legal.
    fn fen(&self) -> String {
        let fen = Fen::from_position(&self.chess, EnPassantMode::Legal).to_string();
        let fields: Vec<_> = fen.split(' ').take(4).collect();
        format!("{} {} {}", fields.join(" "), self.halfmove, self.fullmove)
    }
}

/// Sets up a starting position or a FEN with at least placement and side to
/// move. A FEN takes defaults for missing fields and ignores fields after the
/// sixth. The exact word `moves` starts the optional move list.
fn reference_position<'a>(mut tokens: impl Iterator<Item = &'a str>) -> Result<Tracked, String> {
    let mut tokens = tokens.by_ref().peekable();
    let mut position = match tokens.next() {
        Some("startpos") => Tracked::from_fen(Tracked::STARTING)?,
        Some("fen") => {
            let mut fields: Vec<_> =
                std::iter::from_fn(|| tokens.next_if(|&token| token != "moves"))
                    .take(6)
                    .collect();
            if fields.len() < 2 {
                return Err("expected piece placement and side to move".to_owned());
            }
            // Consume any remaining FEN tokens up to the move list.
            while tokens.next_if(|&token| token != "moves").is_some() {}
            fields.extend(["-", "-", "0", "1"].into_iter().skip(fields.len() - 2));
            Tracked::from_fen(&fields.join(" "))?
        }
        _ => return Err("expected startpos or fen".to_owned()),
    };
    match tokens.next() {
        None => return Ok(position),
        Some("moves") => {}
        Some(token) => return Err(format!("expected moves, got {token:?}")),
    }
    // The counters change as `rules` changes them.
    for token in tokens {
        let movement = reference_move(&position.chess, &token.to_ascii_lowercase())
            .ok_or_else(|| format!("illegal move {token}"))?;
        position.halfmove = if movement.is_zeroing() {
            0
        } else {
            position.halfmove.saturating_add(1)
        };
        let mover = movement
            .from()
            .and_then(|square| position.chess.board().color_at(square));
        if mover == Some(Color::Black) {
            position.fullmove = position.fullmove.saturating_add(1);
        }
        position.earlier.push(position.chess.clone());
        position.chess.play_unchecked(movement);
    }
    Ok(position)
}

/// Checks the text of a UCI FEN. Apart from the complete castling fields
/// `KK` and `H`, it follows `rules::Position::from_fen`.
/// Shakmaty also reads missing fields,
/// pockets, promoted pieces, check counters, `_` between fields, castling by
/// file, clocks beyond `u32` and a fullmove number of 0. The rules about
/// kings, pawns on ranks 1 and 8, castling pieces and the en passant pawn
/// are left to shakmaty. Returns the move counters as fisher reads them.
fn check_fen_text(fen: &str) -> Result<(u64, u64), &'static str> {
    let [pieces, color, castling, en_passant, halfmove, fullmove] =
        command_tokens(fen).collect::<Vec<_>>()[..]
    else {
        return Err("FEN must have six fields");
    };
    let ranks: Vec<_> = pieces.split('/').collect();
    if ranks.len() != 8 {
        return Err("piece placement must have eight ranks");
    }
    for rank in ranks {
        let mut file = 0;
        for byte in rank.bytes() {
            if file >= 8 {
                return Err("each rank must have eight files");
            }
            match byte {
                b'1'..=b'8' => file += byte - b'0',
                b'p' | b'n' | b'b' | b'r' | b'q' | b'k' | b'P' | b'N' | b'B' | b'R' | b'Q'
                | b'K' => file += 1,
                _ => return Err("unknown piece letter in FEN"),
            }
        }
        if file != 8 {
            return Err("each rank must have eight files");
        }
    }
    let en_passant_rank = match color {
        "w" => b'6',
        "b" => b'3',
        _ => return Err("side to move must be w or b"),
    };
    if !matches!(castling, "-" | "KK" | "H") {
        let mut seen = Vec::new();
        for letter in castling.chars() {
            if !"KQkq".contains(letter) {
                return Err("castling rights must use K, Q, k, q, or -");
            }
            if seen.contains(&letter) {
                return Err("castling rights must not contain duplicates");
            }
            seen.push(letter);
        }
    }
    match *en_passant.as_bytes() {
        [b'-'] => {}
        [b'a'..=b'h', rank] if rank == en_passant_rank => {}
        [b'a'..=b'h', b'1'..=b'8'] => {
            return Err("en passant square has the wrong rank for the side to move");
        }
        _ => return Err("invalid en passant square"),
    }
    let decimal = |text: &str| {
        text.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| text.parse::<u64>().ok())
            .flatten()
    };
    let halfmove = decimal(halfmove).ok_or("halfmove clock must be an unsigned decimal integer")?;
    let fullmove = decimal(fullmove)
        .filter(|&number| number > 0)
        .ok_or("fullmove number must be a positive decimal integer")?;
    Ok((halfmove, fullmove))
}

fn reference_move(position: &Chess, text: &str) -> Option<Move> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| UciMove::from_standard(movement).to_string() == text)
}

fn reference_listed_move(word: &str) -> Option<String> {
    let word = word.to_ascii_lowercase();
    match word.parse::<UciMove>().ok()? {
        UciMove::Null
        | UciMove::Normal {
            promotion: None | Some(Role::Knight | Role::Bishop | Role::Rook | Role::Queen),
            ..
        } => Some(word),
        UciMove::Normal { .. } | UciMove::Put { .. } => None,
    }
}

fn bestmove_words(line: &str) -> Option<(&str, Option<&str>)> {
    let text = line.strip_prefix("bestmove ")?;
    let (movement, ponder) = match text.split_once(" ponder ") {
        Some((movement, ponder)) if uci_move_matches(ponder) => (movement, Some(ponder)),
        Some(_) => return None,
        None => (text, None),
    };
    (movement == "0000" || uci_move_matches(movement)).then_some((movement, ponder))
}

fn reply_matches(expected: &str, actual: &str) -> bool {
    match expected {
        "id name fisher {version}" => {
            actual == concat!("id name fisher ", env!("CARGO_PKG_VERSION"))
        }
        // The README makes the full spelling special for a single `< ` record at
        // any literal positive depth, and the short spelling at depth 4 only;
        // `{depth}` belongs to `<* ` alone.
        _ if search_info(expected).is_some_and(|info| {
            info.valid(true)
                && positive_decimal(info.depth)
                && (info.full.is_some() || info.depth == "4")
        }) =>
        {
            search_info_matches(expected, actual)
        }
        "info string {message}" => actual.starts_with("info string "),
        _ if let Some(required) = expected
            .strip_prefix("info string {message:")
            .and_then(|text| text.strip_suffix('}')) =>
        {
            actual
                .strip_prefix("info string ")
                .is_some_and(|message| message.contains(required))
        }
        _ => expected == actual,
    }
}

/// The deepest searched line whose principal variation the runner replays,
/// and the deepest `{score}` that must come from a position the tests of
/// `search` compare with plain minimax at depths 1 to 4. Deeper lines get the
/// spelling, length and node-rate checks only, as the `full-spelling` fixture
/// in `uci-runner/` expects.
const REPLAY_DEPTH: u8 = 4;

/// Whether fisher's search looks past the horizon (fisher-esh). fisher-esh.5
/// sets it when its search does: the replay of D5 then accepts a variation
/// that runs past the depth under fisher-r6y D141 to D143 and D151
/// (`principal_variation::verify_past_the_horizon_after`), and with a
/// `SyzygyPath`, outside a root the tables rank, under D142 too
/// (`principal_variation::verify_past_the_horizon_with_tables`, fisher-esh.10).
const SEARCH_LOOKS_PAST_THE_HORIZON: bool = true;

thread_local! {
    /// What the runner expects on this thread: `SEARCH_LOOKS_PAST_THE_HORIZON`,
    /// unless a test of the runner asks for the other with `with_horizon`.
    static LOOKS_PAST_THE_HORIZON: std::cell::Cell<bool> =
        const { std::cell::Cell::new(SEARCH_LOOKS_PAST_THE_HORIZON) };
}

/// Whether the runner expects a search that looks past the horizon: a
/// principal variation and a mate distance may then exceed the depth, and
/// the replay of D5 follows D141 to D143 and D151.
fn looks_past_the_horizon() -> bool {
    LOOKS_PAST_THE_HORIZON.with(std::cell::Cell::get)
}

/// Runs `run` with the runner expecting a search that looks past the
/// horizon, or not, on this thread.
fn with_horizon<T>(looks_past: bool, run: impl FnOnce() -> T) -> T {
    let before = LOOKS_PAST_THE_HORIZON.with(|cell| cell.replace(looks_past));
    let result = run();
    LOOKS_PAST_THE_HORIZON.with(|cell| cell.set(before));
    result
}

/// Every full-spelling searched line carries
/// `seldepth N` right after `depth D`, as Stockfish 19 sends it
/// (`verification/expectations/past-the-horizon/seldepth/`). A record may state N, or
/// leave the slot out, which reads as `seldepth {seldepth}`.
const SEARCH_SENDS_SELDEPTH: bool = true;

thread_local! {
    /// What the runner expects on this thread: `SEARCH_SENDS_SELDEPTH`,
    /// unless a test of the runner asks for the other with `with_seldepth`.
    static SENDS_SELDEPTH: std::cell::Cell<bool> =
        const { std::cell::Cell::new(SEARCH_SENDS_SELDEPTH) };
}

/// Whether the runner expects `seldepth` in every full-spelling searched line.
fn sends_seldepth() -> bool {
    SENDS_SELDEPTH.with(std::cell::Cell::get)
}

/// Runs `run` with the runner expecting `seldepth`, or not, on this thread.
fn with_seldepth<T>(sends: bool, run: impl FnOnce() -> T) -> T {
    let before = SENDS_SELDEPTH.with(|cell| cell.replace(sends));
    let result = run();
    SENDS_SELDEPTH.with(|cell| cell.set(before));
    result
}

/// The positions where a transcript leaves the score open. The tests of
/// `search` compare each of them with plain minimax at depths 1 to 4.
const OPEN_SCORES: &str = include_str!("../../../verification/fixtures/open-scores.txt");

#[test]
fn single_replies_keep_allowances_to_literal_depths() {
    let cases = [
        (
            "info depth {depth} score cp 0 nodes 20",
            "info depth 1 score cp 0 nodes 20",
        ),
        (
            "info depth 3 score {score} nodes {nodes}",
            "info depth 3 score cp 0 nodes 8902",
        ),
        (
            "info depth {depth} multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}",
            "info depth 1 seldepth 1 multipv 1 score cp 0 nodes 20 nps 20000 time 1 pv e2e4",
        ),
    ];
    for (expected, actual) in cases {
        assert!(
            !reply_matches(expected, actual),
            "{expected:?} must compare exactly"
        );
    }
    assert!(reply_matches(
        "info depth 4 score {score} nodes {nodes}",
        "info depth 4 score cp 0 nodes 206603",
    ));
    for (expected, actual) in [
        (
            "info depth 1 multipv 1 score cp 0 nodes 20 nps {nps} time {time} pv {pv}",
            "info depth 1 seldepth 1 multipv 1 score cp 0 nodes 20 nps 20000 time 1 pv g1h3",
        ),
        (
            "info depth 7 multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}",
            "info depth 7 seldepth 7 multipv 1 score cp 0 nodes 1 nps 1000 time 1 pv e2e4",
        ),
    ] {
        assert!(
            reply_matches(expected, actual),
            "{expected:?} must accept {actual:?}"
        );
    }
}

#[test]
fn info_allowance_matches_the_documented_grammar() {
    // The grammar of a search that stops at the horizon (fisher-esh.2).
    with_horizon(false, || {
        let expected =
            "info depth 4 multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}";
        // The allowance pattern in verification/expectations/README.md sets these results.
        let cases = [
            ("cp 0 nodes 0 nps 0 time 1 pv a7a8q", true),
            (
                "cp 100 nodes 197281 nps 197281000 time 1 pv b1a3 b8a6",
                true,
            ),
            ("cp -100 nodes 20 nps 20000 time 1 pv b1a3", true),
            ("mate 2 nodes 20 nps 20000 time 1 pv b1a3", true),
            (
                "mate -2 nodes 20 nps 20000 time 1 pv b1a3 b8a6 g1f3 g8f6",
                true,
            ),
            ("cp 0 nodes 020 nps 20000 time 1 pv b1a3", false),
            ("cp +-100 nodes 20 nps 20000 time 1 pv b1a3", false),
            ("mate 0 nodes 20 nps 20000 time 1 pv b1a3", false),
            ("cp 0 nodes 20 nps 20000 time 01 pv b1a3", false),
            ("cp 0 nodes 1 nps 020 time 50 pv b1a3", false),
            ("cp 0 nodes 0 nps 00 time 1 pv a7a8q", false),
            ("cp 0 nodes 20 nps -1 time 1 pv b1a3", false),
            ("cp 0 nodes 20 nps 20000 time 1 pv 0000", false),
            ("cp 0 nodes 20 nps 20000 time 1 pv a7a8K", false),
            ("cp 0 nodes 0 nps 0 time 1 pv a7a8k", false),
            ("cp 0 nodes 0 nps 0 time 1 pv a7a8p", false),
            ("cp 0 nodes 20 nps 20000 time 1 pv b1a3 ", false),
            ("cp 0 nodes 20 nps 20000 time 1 pv b1a3  b8a6", false),
            (
                "cp 0 nodes 20 nps 20000 time 1 pv b1a3 b8a6 g1f3 g8f6 a2a3",
                false,
            ),
        ];

        for (suffix, matches) in cases {
            let actual = format!("info depth 4 seldepth 4 multipv 1 score {suffix}");
            assert_eq!(search_info_matches(expected, &actual), matches, "{actual}");
        }
    })
}

/// The `seldepth` slot staged for fisher-esh.6
/// (`verification/expectations/past-the-horizon/seldepth/README.md`).
#[test]
fn seldepth_follows_depth_once_fisher_sends_it() {
    let line = |rest: &str| {
        format!("info depth 3 {rest} score cp 0 nodes 20 nps 20000 time 1 pv b1a3 b8a6")
    };
    let implicit =
        "info depth 3 multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}";
    let explicit = "info depth 3 seldepth {seldepth} multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}";
    let literal = "info depth 3 seldepth 5 multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}";
    with_seldepth(true, || {
        let cases = [
            ("seldepth 5 multipv 1", [true, true, true]),
            // Below the depth when every line ends before it (D151), but
            // never below the principal variation's length.
            ("seldepth 2 multipv 1", [true, true, false]),
            ("seldepth 1 multipv 1", [false, false, false]),
            ("seldepth 12 multipv 1", [true, true, false]),
            ("multipv 1", [false, false, false]),
            ("multipv 1 seldepth 5", [false, false, false]),
            ("seldepth 0 multipv 1", [false, false, false]),
            ("seldepth 05 multipv 1", [false, false, false]),
            ("seldepth -5 multipv 1", [false, false, false]),
            ("seldepth {seldepth} multipv 1", [false, false, false]),
        ];
        for (rest, verdicts) in cases {
            let actual = line(rest);
            for (expected, verdict) in [implicit, explicit, literal].into_iter().zip(verdicts) {
                assert_eq!(
                    search_info_matches(expected, &actual),
                    verdict,
                    "{expected:?} against {actual:?}"
                );
            }
        }
        assert!(search_info("info depth 3 seldepth 0 multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}").is_some_and(|info| !info.valid(true)));
        assert!(
            search_info(
                "info depth 3 seldepth 1 multipv 1 score cp 0 nodes 1 nps 1000 time 1 pv b1a3 b8a6"
            )
            .is_some_and(|info| !info.valid(true))
        );
    });
    with_seldepth(false, || {
        assert!(search_info_matches(implicit, &line("multipv 1")));
        assert!(!search_info_matches(
            implicit,
            &line("seldepth 5 multipv 1")
        ));
        assert!(search_info(literal).is_some_and(|info| !info.valid(true)));
    });
}

/// `e2e4` scores cp 32 at depth 1 (verification/expectations/piece-square-tables/pesto.py; reference.py
/// `--evaluation=tables`).
#[test]
fn a_record_with_seldepth_loads_only_once_fisher_sends_it_under_the_tables() -> io::Result<()> {
    record_with_seldepth("cp 32")
}

fn record_with_seldepth(score: &str) -> io::Result<()> {
    let record = format!(
        "info depth 1 seldepth 1 multipv 1 score {score} nodes 20 nps {{nps}} time {{time}} pv e2e4"
    );
    let info = format!(
        "info depth 1 seldepth 1 multipv 1 score {score} nodes 20 nps 20000 time 1 pv e2e4"
    );
    let transcript =
        format!("> position startpos\n> go depth 1\n< {record}\n< bestmove e2e4\n! exit\n");
    let replies = || vec![vec![], vec![info.as_str(), "bestmove e2e4"]];
    with_seldepth(true, || {
        run_against_fake_with_allowances(&transcript, replies())
    })?;
    let error = with_seldepth(false, || {
        rejection(run_against_fake_with_allowances(&transcript, replies()))
    });
    assert_eq!(
        error,
        format!("fake.uci:3: expected {record:?}, got {info:?}")
    );
    let missing = format!("info depth 1 multipv 1 score {score} nodes 20 nps 20000 time 1 pv e2e4");
    let error = with_seldepth(true, || {
        rejection(run_against_fake_with_allowances(
            &transcript,
            vec![vec![], vec![missing.as_str(), "bestmove e2e4"]],
        ))
    });
    assert!(error.contains(&missing), "{error}");
    Ok(())
}

struct SearchInfo<'a> {
    depth: &'a str,
    score: &'a str,
    nodes: &'a str,
    full: Option<FullSearchInfo<'a>>,
}

struct FullSearchInfo<'a> {
    /// The `seldepth` slot right after `depth`, when the line has one.
    seldepth: Option<&'a str>,
    multipv: u8,
    time: &'a str,
    nps: &'a str,
    tbhits: Option<&'a str>,
    pv: &'a str,
}

fn search_info(text: &str) -> Option<SearchInfo<'_>> {
    let (depth, rest) = text.strip_prefix("info depth ")?.split_once(" score ")?;
    let (score, rest) = rest.split_once(" nodes ")?;
    let (depth, nodes, full) = if let Some((depth, multipv)) = depth.split_once(" multipv ") {
        let (depth, seldepth) = match depth.split_once(" seldepth ") {
            Some((depth, seldepth)) => (depth, Some(seldepth)),
            None => (depth, None),
        };
        let multipv = positive_decimal(multipv).then(|| multipv.parse().ok())??;
        let (nodes, rest) = rest.split_once(" nps ")?;
        let (nps, rest) = rest.split_once(" time ")?;
        let (nps, tbhits) = match nps.split_once(" tbhits ") {
            Some((nps, hits)) => (nps, Some(hits)),
            None => (nps, None),
        };
        let (time, pv) = rest.split_once(" pv ")?;
        (
            depth,
            nodes,
            Some(FullSearchInfo {
                seldepth,
                multipv,
                time,
                nps,
                tbhits,
                pv,
            }),
        )
    } else {
        (depth, rest, None)
    };
    Some(SearchInfo {
        depth,
        score,
        nodes,
        full,
    })
}

fn verify_node_rate(info: &SearchInfo<'_>) -> io::Result<()> {
    let Some(full) = &info.full else {
        return Ok(());
    };
    let nodes = info.nodes.parse::<u64>().map_err(io::Error::other)?;
    let time = full.time.parse::<u64>().map_err(io::Error::other)?;
    let nps = full.nps.parse::<u64>().map_err(io::Error::other)?;
    let expected = (u128::from(nodes) * 1000)
        .checked_div(u128::from(time))
        .ok_or_else(|| io::Error::other("searched info reported time 0"))?;
    if u128::from(nps) != expected {
        return Err(io::Error::other(format!(
            "reported nps {nps}, expected {expected} from nodes {nodes} and time {time}"
        )));
    }
    Ok(())
}

impl SearchInfo<'_> {
    fn valid(&self, pattern: bool) -> bool {
        let slot = |text, allowance| pattern && text == allowance;
        (slot(self.depth, "{depth}") || positive_decimal(self.depth))
            && (slot(self.score, "{score}") || score_matches(self.score))
            && (slot(self.nodes, "{nodes}") || nonnegative_decimal(self.nodes))
            && self.full.as_ref().is_none_or(|full| {
                full.seldepth_valid(pattern)
                    && (slot(full.time, "{time}") || positive_decimal(full.time))
                    && (slot(full.nps, "{nps}") || nonnegative_decimal(full.nps))
                    && full
                        .tbhits
                        .is_none_or(|hits| slot(hits, "{tbhits}") || nonnegative_decimal(hits))
                    && (slot(full.pv, "{pv}")
                        || (full.pv.split(' ').all(uci_move_matches)
                            && (looks_past_the_horizon()
                                || full.pv.split(' ').count()
                                    <= self.depth.parse().unwrap_or(usize::MAX))))
            })
    }

    fn matches(&self, actual: &Self) -> bool {
        let slot = |expected, allowance, actual| expected == allowance || expected == actual;
        actual.valid(false)
            && slot(self.depth, "{depth}", actual.depth)
            && slot(self.score, "{score}", actual.score)
            && slot(self.nodes, "{nodes}", actual.nodes)
            && match (&self.full, &actual.full) {
                (None, None) => true,
                (Some(expected), Some(actual)) => {
                    expected.seldepth.is_none_or(|seldepth| {
                        slot(seldepth, "{seldepth}", actual.seldepth.unwrap_or_default())
                    }) && expected.multipv == actual.multipv
                        && slot(expected.time, "{time}", actual.time)
                        && slot(expected.nps, "{nps}", actual.nps)
                        && match (expected.tbhits, actual.tbhits) {
                            (Some("{tbhits}"), Some(hits)) => positive_decimal(hits),
                            (expected, actual) => expected == actual,
                        }
                        && slot(expected.pv, "{pv}", actual.pv)
                }
                _ => false,
            }
    }
}

impl FullSearchInfo<'_> {
    /// The `seldepth` slot (fisher-esh.6): present only once fisher sends it,
    /// then in every line fisher sends. A record may leave it out, which reads
    /// as `{seldepth}`. N is a positive decimal, and the deepest ply a finished
    /// depth reached is at least the length of the principal variation it
    /// played; it may be below the depth (fisher-r6y D151).
    fn seldepth_valid(&self, pattern: bool) -> bool {
        match self.seldepth {
            None => pattern || !sends_seldepth(),
            Some(_) if !sends_seldepth() => false,
            Some("{seldepth}") => pattern,
            Some(seldepth) => {
                positive_decimal(seldepth)
                    && (self.pv == "{pv}"
                        || seldepth
                            .parse::<usize>()
                            .is_ok_and(|seldepth| seldepth >= self.pv.split(' ').count()))
            }
        }
    }
}

fn search_info_matches(expected: &str, actual: &str) -> bool {
    search_info(expected)
        .zip(search_info(actual))
        .is_some_and(|(expected, actual)| expected.matches(&actual))
}

fn score_matches(score: &str) -> bool {
    if let Some(cp) = score.strip_prefix("cp ") {
        nonnegative_decimal(cp) || positive_decimal(cp.strip_prefix('-').unwrap_or(cp))
    } else if let Some(mate) = score.strip_prefix("mate ") {
        positive_decimal(mate.strip_prefix('-').unwrap_or(mate))
    } else {
        false
    }
}

fn nonnegative_decimal(text: &str) -> bool {
    text == "0" || positive_decimal(text)
}

fn uci_move_matches(text: &str) -> bool {
    let ([file_from, rank_from, file_to, rank_to]
    | [
        file_from,
        rank_from,
        file_to,
        rank_to,
        b'q' | b'r' | b'b' | b'n',
    ]) = text.as_bytes()
    else {
        return false;
    };
    (b'a'..=b'h').contains(file_from)
        && (b'a'..=b'h').contains(file_to)
        && (b'1'..=b'8').contains(rank_from)
        && (b'1'..=b'8').contains(rank_to)
}

fn reported_score(text: &str, depth: u8) -> io::Result<i32> {
    let score = checked_score(text)?;
    let Some(mate) = text.strip_prefix("mate ") else {
        return Ok(score);
    };
    let plies = principal_variation::MATE_SCORE - score.abs();
    if plies == 0 {
        return Err(io::Error::other("mate 0 at a searched depth"));
    }
    // Past the horizon a checkmate may lie beyond the depth (D143); the
    // variation must then reach it (`verify_mate_reached`).
    if plies > i32::from(depth) && !looks_past_the_horizon() {
        return Err(io::Error::other(format!(
            "mate {mate} exceeds the search depth {depth}"
        )));
    }
    Ok(score)
}

/// The score of a searched record as the replay takes it, in either kind,
/// with any record: a `cp` outside the range of mate scores, or a mate at a
/// distance a `u8` ply count holds, as `MATE_SCORE` less its plies.
fn checked_score(text: &str) -> io::Result<i32> {
    if let Some(cp) = text.strip_prefix("cp ") {
        // The replay takes a score of `MATE_SCORE - plies` and above as a
        // mate. A `cp` there would pass for one, so the kind is kept by
        // refusing it: UCI writes a mate as `mate N` (the review of pull
        // request #238 saw `cp 99999` pass for `mate 1`).
        let centipawns: i32 = cp.parse().map_err(io::Error::other)?;
        if principal_variation::is_mate(centipawns) {
            return Err(io::Error::other(format!(
                "cp {centipawns} lies in the range of mate scores; a mate is sent as mate N"
            )));
        }
        return Ok(centipawns);
    }
    let mate = text
        .strip_prefix("mate ")
        .ok_or_else(|| io::Error::other("missing score"))?
        .parse::<i16>()
        .map(i32::from)
        .map_err(io::Error::other)?;
    let plies = 2 * mate.abs() - i32::from(mate > 0);
    if plies > i32::from(u8::MAX) {
        return Err(io::Error::other(format!(
            "mate {mate} is {plies} plies, more than a mate distance holds"
        )));
    }
    let sign = if mate < 0 { -1 } else { 1 };
    Ok(sign * (principal_variation::MATE_SCORE - plies))
}

/// A mate score is as many plies as its principal variation has moves: the
/// variation runs to the checkmate (D143). The runner asks it above
/// `REPLAY_DEPTH`, where the board is not replayed; below, the replay of D5
/// asks more.
fn verify_mate_reached(score: &str, pv: &str) -> io::Result<()> {
    let Some(mate) = score
        .strip_prefix("mate ")
        .and_then(|mate| mate.parse::<i32>().ok())
    else {
        return Ok(());
    };
    let plies = 2 * mate.abs() - i32::from(mate > 0);
    let moves = pv.split(' ').count();
    if usize::try_from(plies).ok() == Some(moves) {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "mate {mate} is {plies} plies, but the principal variation has {moves} moves"
        )))
    }
}

/// A `{score}` at depths 1 to `REPLAY_DEPTH` must come from a position
/// listed in `verification/fixtures/open-scores.txt`.
fn verify_open_score_is_covered(position: &Tracked, depth: u8) -> io::Result<()> {
    let fen = position.fen();
    let covered = OPEN_SCORES.lines().any(|listed| listed == fen);
    if covered {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{{score}} at depth {depth} from {fen} is not compared with plain minimax. \
             Add the position to verification/fixtures/open-scores.txt"
        )))
    }
}

fn positive_decimal(text: &str) -> bool {
    matches!(text.as_bytes().first(), Some(b'1'..=b'9'))
        && text.bytes().all(|byte| byte.is_ascii_digit())
}

trait TranscriptIo {
    fn send(&mut self, command: &[u8]) -> io::Result<()>;
    fn close_input(&mut self);
    fn now(&self) -> Instant;
    fn read_reply(&mut self, deadline: Instant) -> io::Result<Option<String>>;
    /// Waits for fisher to exit, with its input kept open unless the
    /// transcript closed it, and says how it ended. The verdict on that is
    /// `exit_verdict`'s, for every runner.
    fn wait_for_exit(&mut self, timeout: Duration) -> io::Result<Ending>;

    /// Waits for a clean exit.
    fn wait_for_success(&mut self, timeout: Duration) -> io::Result<()> {
        exit_verdict(ExpectedExit::Clean, self.wait_for_exit(timeout)?)
    }
}

/// How fisher ended, as a runner observed it.
#[derive(Clone, Copy, Debug)]
enum Ending {
    Code(i32),
    Signal,
}

/// The exit a transcript expects: `! exit` or `! fail`.
#[derive(Clone, Copy, Debug)]
enum ExpectedExit {
    Clean,
    /// A non-zero code, not a signal: D102 has fisher end itself.
    Failed,
}

/// The one verdict on how fisher ended, which the live runner and the
/// scripted one share.
fn exit_verdict(expected: ExpectedExit, ending: Ending) -> io::Result<()> {
    match (expected, ending) {
        (ExpectedExit::Clean, Ending::Code(0)) => Ok(()),
        (ExpectedExit::Failed, Ending::Code(0)) => Err(io::Error::other(
            "fisher exited cleanly where the transcript expects a failed exit",
        )),
        (ExpectedExit::Clean, Ending::Code(status)) => Err(io::Error::other(format!(
            "fisher exited with status {status}"
        ))),
        (ExpectedExit::Failed, Ending::Code(_)) => Ok(()),
        (ExpectedExit::Clean | ExpectedExit::Failed, Ending::Signal) => Err(io::Error::other(
            format!("fisher was ended by a signal where the transcript expects {expected:?}"),
        )),
    }
}

struct Engine {
    child: Option<Child>,
    output: Receiver<io::Result<String>>,
}

impl Engine {
    fn start() -> io::Result<Self> {
        Self::start_with_args(&[])
    }

    fn start_exact() -> io::Result<Self> {
        let mut session = Session::new(Self::start()?, HANG_TIMEOUT);
        transcript_replay::play_prefix(&mut session)?;
        Ok(session.io)
    }

    fn start_with_args(args: &[&str]) -> io::Result<Self> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fisher"));
        command.args(args).current_dir(repository_root());
        Self::spawn(&mut command)
    }

    /// Runs `command` where fisher would run, for checking the runner itself.
    fn spawn(command: &mut Command) -> io::Result<Self> {
        let mut child = {
            // On macOS, concurrent spawns can inherit each other's pipes and delay EOF.
            static SPAWN: Mutex<()> = Mutex::new(());
            let _guard = SPAWN
                .lock()
                .map_err(|_| io::Error::other("fisher spawn lock is poisoned"))?;
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?
        };
        let (sender, output) = mpsc::channel();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("missing fisher stdout"))?;

        thread::Builder::new().spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        })?;

        Ok(Self {
            child: Some(child),
            output,
        })
    }
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

impl TranscriptIo for Engine {
    fn send(&mut self, command: &[u8]) -> io::Result<()> {
        let stdin = self
            .child
            .as_mut()
            .and_then(|child| child.stdin.as_mut())
            .ok_or_else(|| io::Error::other("fisher stdin is closed"))?;
        stdin.write_all(command)?;
        stdin.flush()
    }

    fn close_input(&mut self) {
        if let Some(child) = &mut self.child {
            drop(child.stdin.take());
        }
    }

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn read_reply(&mut self, deadline: Instant) -> io::Result<Option<String>> {
        let remaining = deadline.saturating_duration_since(self.now());
        if remaining.is_zero() {
            return Err(read_timeout());
        }
        let result = self.output.recv_timeout(remaining);
        if self.now() >= deadline {
            return Err(read_timeout());
        }
        match result {
            Ok(line) => line.map(Some),
            Err(mpsc::RecvTimeoutError::Disconnected) => Ok(None),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(read_timeout()),
        }
    }

    fn wait_for_exit(&mut self, timeout: Duration) -> io::Result<Ending> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| io::Error::other("already waited for fisher to exit"))?;
        // Keep stdin open during the wait unless the transcript closed it.
        let _stdin = child.stdin.take();
        let status = child.wait_timeout(timeout)?;
        if status.is_none() {
            drop(child.kill());
            drop(child.wait());
        }
        self.child = None;
        let status = status.ok_or_else(exit_timeout)?;
        Ok(status.code().map_or(Ending::Signal, Ending::Code))
    }
}

fn read_timeout() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "timed out reading fisher stdout")
}

fn name_read_timeout(error: io::Error, read: impl std::fmt::Display) -> io::Error {
    if error.kind() == io::ErrorKind::TimedOut {
        io::Error::new(error.kind(), format!("{read}: {error}"))
    } else {
        error
    }
}

fn exit_timeout() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "timed out waiting for fisher to exit",
    )
}

/// The runner's model of fisher. It knows a search's position only when the
/// search started while fisher was known to be idle, from a position sent
/// while fisher was known to be idle. It never predicts a race: a command
/// sent while a search might still be running makes the position unknown.
struct Session<I> {
    io: I,
    timeout: Duration,
    /// fisher's position, or `None` when the runner cannot know it.
    position: Option<Tracked>,
    tablebase_path: Option<String>,
    /// The options of D155 the session set, for the replay with the tables.
    table_options: principal_variation::TableOptions,
    /// Each search whose `bestmove` the runner has not read, oldest first.
    /// Each one was certainly started, so each gets exactly one `bestmove`.
    searches: VecDeque<Search>,
    /// A `go` was sent while a search might still be running. The runner
    /// cannot tell whether fisher started it, so it cannot tell which search
    /// any later output belongs to, for the rest of the session.
    lost: bool,
    /// `quit` was sent: fisher reads nothing after it.
    quit: bool,
    /// The last byte sent was CR. Every record ends a line, so no line spans
    /// two records, but an LF that starts one may end no line.
    previous_cr: bool,
    requested_variations: std::num::NonZeroU8,
    input_closed: Option<()>,
    finished_depth: Option<FinishedDepth>,
    legal_best_moves: Vec<String>,
}

struct Search {
    position: Option<Tracked>,
    eligible_root_moves: Option<Vec<String>>,
    tablebase_path: Option<String>,
    table_options: principal_variation::TableOptions,
    tables: Option<principal_variation::Tables>,
    infinite: bool,
    pondering: bool,
    /// `stop` was sent: fisher finishes this search before it reads on.
    stopped: bool,
    requested_variations: std::num::NonZeroU8,
    limits: transcript_replay::playback::Limits,
    ranked_score: Option<(i32, i32)>,
    first_score: Option<i32>,
}

impl Search {
    fn holds_move(&self) -> bool {
        self.infinite || self.pondering
    }

    fn new<'a>(
        position: Option<Tracked>,
        tablebase_path: Option<String>,
        table_options: principal_variation::TableOptions,
        requested_variations: std::num::NonZeroU8,
        tokens: impl Iterator<Item = &'a str>,
    ) -> Self {
        let mut infinite = false;
        let mut pondering = false;
        let mut listed = None;
        let tokens: Vec<_> = tokens.collect();
        let limits = transcript_replay::playback::Limits::read(tokens.iter().copied());
        let mut tokens = tokens.into_iter().peekable();
        while let Some(token) = tokens.next() {
            match token {
                "infinite" => infinite = true,
                "ponder" => pondering = true,
                "searchmoves" => {
                    let moves = listed.get_or_insert_with(Vec::new);
                    while let Some(movement) =
                        tokens.peek().and_then(|word| reference_listed_move(word))
                    {
                        moves.push(movement);
                        tokens.next();
                    }
                }
                _ => {}
            }
        }
        let eligible_root_moves = position.as_ref().zip(listed).map(|(position, listed)| {
            let mut legal: Vec<_> = position
                .chess
                .legal_moves()
                .into_iter()
                .map(|movement| UciMove::from_standard(movement).to_string())
                .collect();
            if legal.iter().any(|movement| listed.contains(movement)) {
                legal.retain(|movement| listed.contains(movement));
            }
            legal
        });
        Self {
            position,
            eligible_root_moves,
            tablebase_path,
            table_options,
            tables: None,
            infinite,
            pondering,
            stopped: false,
            requested_variations,
            limits,
            ranked_score: None,
            first_score: None,
        }
    }

    fn prepare_tables(&mut self) -> io::Result<()> {
        if self.tables.is_none()
            && let Some(path) = &self.tablebase_path
        {
            let separator = if cfg!(windows) { ';' } else { ':' };
            let directories: Vec<_> = path
                .split(separator)
                .filter(|directory| !directory.is_empty())
                .map(|directory| repository_root().join(directory))
                .collect();
            self.tables = Some(
                principal_variation::Tables::open(directories.iter().map(PathBuf::as_path))?
                    .with_options(self.table_options),
            );
        }
        Ok(())
    }
}

/// The searched lines of the last finished depth, in the order they arrived.
struct FinishedDepth {
    depth: u8,
    totals: [String; 3],
    root_moves: Vec<String>,
    ponder_move: Option<String>,
    last_score: i32,
    consecutive: bool,
}

impl FinishedDepth {
    fn observe(
        &mut self,
        depth: u8,
        info: &FullSearchInfo<'_>,
        totals: [&str; 3],
        root_move: &str,
        score: i32,
    ) -> io::Result<()> {
        if depth != self.depth || totals != self.totals.each_ref().map(String::as_str) {
            return Err(io::Error::other(
                "variations of a finished depth disagree on depth, nodes, time or nps",
            ));
        }
        let expected = self.root_moves.len() + 1;
        if usize::from(info.multipv) != expected {
            return Err(io::Error::other(format!(
                "expected multipv {expected}, got {}",
                info.multipv
            )));
        }
        if self.root_moves.iter().any(|movement| movement == root_move) {
            return Err(io::Error::other(format!(
                "repeated root move {root_move} at depth {depth}"
            )));
        }
        if self.last_score < score {
            return Err(io::Error::other(format!(
                "variations are out of score order at depth {depth}"
            )));
        }
        self.root_moves.push(root_move.to_owned());
        self.last_score = score;
        Ok(())
    }
}

impl<I: TranscriptIo> Session<I> {
    fn new(io: I, timeout: Duration) -> Self {
        Self {
            io,
            timeout,
            position: Tracked::from_fen(Tracked::STARTING).ok(),
            tablebase_path: None,
            table_options: principal_variation::TableOptions::DEFAULT,
            searches: VecDeque::new(),
            lost: false,
            quit: false,
            previous_cr: false,
            requested_variations: std::num::NonZeroU8::MIN,
            input_closed: None,
            finished_depth: None,
            legal_best_moves: Vec::new(),
        }
    }

    fn play(
        &mut self,
        name: &str,
        records: Vec<(usize, Record<'_>)>,
        mut observe_reply: impl FnMut(&str),
    ) -> io::Result<Vec<String>> {
        for (index, record) in records {
            self.play_record(record, &mut observe_reply)
                .map_err(|error| {
                    io::Error::new(error.kind(), format!("{name}.uci:{}: {error}", index + 1))
                })?;
        }
        Ok(std::mem::take(&mut self.legal_best_moves))
    }

    fn play_record(
        &mut self,
        record: Record<'_>,
        observe_reply: &mut impl FnMut(&str),
    ) -> io::Result<()> {
        match record {
            Record::Send(command) => {
                self.io.send(&command)?;
                self.track_input(&command);
                Ok(())
            }
            Record::CloseInput => {
                self.io.close_input();
                self.input_closed = Some(());
                Ok(())
            }
            Record::Observe(pattern, delimiter) => {
                self.observe(pattern.as_ref(), delimiter, observe_reply)
            }
        }
    }

    /// Splits input into lines as `uci` does: CR ends a line, and so does LF
    /// unless it follows CR.
    fn track_input(&mut self, bytes: &[u8]) {
        let mut line = Vec::new();
        for &byte in bytes {
            if byte == b'\r' || (byte == b'\n' && !self.previous_cr) {
                self.track_line(&std::mem::take(&mut line));
            } else if byte != b'\n' {
                line.push(byte);
            }
            self.previous_cr = byte == b'\r';
        }
    }

    /// Follows one command. Pondering and infinite searches keep fisher
    /// busy, so it rejects `position` and `go`. After `ponderhit`, only
    /// `infinite` guarantees the search is still busy. After `stop`,
    /// fisher finishes the search before reading the next command.
    fn track_line(&mut self, line: &[u8]) {
        if self.quit {
            return;
        }
        let text = String::from_utf8_lossy(line);
        let mut tokens = command_tokens(&text);
        let running = self.searches.back().filter(|search| !search.stopped);
        let maybe_running = running.is_some();
        match reference_command(&mut tokens) {
            // These commands leave the position known while the move
            // cannot be released.
            Some("position" | "go" | "ucinewgame") if running.is_some_and(Search::holds_move) => {}
            Some("position" | "ucinewgame") if maybe_running => self.position = None,
            // A position fisher rejects leaves its position in place.
            Some("position") => {
                if let Ok(position) = reference_position(tokens) {
                    self.position = Some(position);
                }
            }
            Some("go") if maybe_running => self.lost = true,
            Some("go") => self.searches.push_back(Search::new(
                self.position.clone(),
                self.tablebase_path.clone(),
                self.table_options,
                self.requested_variations,
                tokens,
            )),
            Some("setoption") => self.track_tablebase_option(tokens, maybe_running),
            Some(command @ ("ponderhit" | "stop")) => {
                if let Some(search) = self.searches.back_mut() {
                    search.pondering &= command != "ponderhit";
                    search.stopped |= command == "stop";
                }
            }
            Some("quit") => self.quit = true,
            _ => {}
        }
    }

    fn track_tablebase_option<'a>(
        &mut self,
        tokens: impl Iterator<Item = &'a str>,
        maybe_running: bool,
    ) {
        if maybe_running {
            return;
        }
        let fields: Vec<_> = tokens.collect();
        let [_, name, option @ ..] = fields.as_slice() else {
            return;
        };
        if name.eq_ignore_ascii_case("SyzygyPath") {
            match option {
                [] | ["value"] | ["value", "<empty>"] => self.tablebase_path = None,
                ["value", directories @ ..] => self.tablebase_path = Some(directories.join(" ")),
                _ => {}
            }
        }
        if let Some(count) = transcript_replay::playback::changed_multipv(name, option) {
            self.requested_variations = count;
        }
        track_table_option(&mut self.table_options, name, option);
    }

    /// The position of the search whose output the runner reads now.
    fn search_position(&self, need: &str) -> io::Result<Tracked> {
        self.searches
            .front()
            .and_then(|search| search.position.clone())
            .filter(|_| !self.lost)
            .ok_or_else(|| {
                io::Error::other(format!(
                    "{need} from a search whose position the runner cannot know: a position \
                     or go was sent while a search might still be running. Read bestmove \
                     before sending it, or use a literal value"
                ))
            })
    }

    fn observe(
        &mut self,
        pattern: Option<&SearchInfo<'_>>,
        delimiter: Delimiter<'_>,
        observe_reply: &mut impl FnMut(&str),
    ) -> io::Result<()> {
        let deadline = self.io.now() + self.timeout;
        let actual = loop {
            let actual = self.io.read_reply(deadline)?;
            if let Some(reply) = &actual {
                observe_reply(reply);
            }
            let info = actual.as_deref().and_then(search_info);
            if let Some(info) = &info {
                verify_node_rate(info)?;
                if let Some(full) = &info.full {
                    self.verify_eligible_root_move(full.pv.split(' ').next().unwrap_or_default())?;
                }
            }
            if let Some((pattern, info)) = pattern.zip(info.as_ref())
                && pattern.matches(info)
            {
                self.verify_search_info(pattern.score, info)?;
            } else {
                break actual;
            }
        };
        match (delimiter, actual) {
            (Delimiter::Reply(expected), Some(actual)) => self.expect_reply(expected, &actual),
            (Delimiter::Reply(expected), None) => Err(io::Error::other(format!(
                "stdout closed while expecting {expected:?}"
            ))),
            (Delimiter::Exit | Delimiter::Fail, Some(extra)) => {
                Err(io::Error::other(format!("unexpected output {extra:?}")))
            }
            (Delimiter::Exit, None) => {
                exit_verdict(ExpectedExit::Clean, self.io.wait_for_exit(self.timeout)?)
            }
            (Delimiter::Fail, None) => {
                exit_verdict(ExpectedExit::Failed, self.io.wait_for_exit(self.timeout)?)
            }
        }
    }

    fn expect_reply(&mut self, expected: &str, actual: &str) -> io::Result<()> {
        if expected.starts_with("bestmove ") {
            return self.expect_bestmove(expected, actual);
        }
        if !reply_matches(expected, actual) {
            return Err(io::Error::other(format!(
                "expected {expected:?}, got {actual:?}"
            )));
        }
        if let Some((pattern, info)) = search_info(expected).zip(search_info(actual)) {
            self.verify_search_info(pattern.score, &info)?;
        } else if let Some(finished) = &mut self.finished_depth {
            finished.consecutive = false;
        }
        Ok(())
    }

    fn expect_bestmove(&mut self, expected: &str, actual: &str) -> io::Result<()> {
        let (movement, ponder) = bestmove_words(actual).ok_or_else(|| {
            io::Error::other(format!(
                "expected {expected:?}, got {actual:?} (invalid bestmove)"
            ))
        })?;
        self.verify_eligible_root_move(movement)?;
        if expected == LEGAL_BESTMOVE {
            let position = self.search_position("bestmove {legal}")?;
            if reference_move(&position.chess, movement).is_none() {
                return Err(io::Error::other(format!("bestmove {movement} is illegal")));
            }
        }
        self.verify_bestmove_variation(movement, ponder)?;
        if expected != LEGAL_BESTMOVE
            && !bestmove_words(expected).is_some_and(|(literal, literal_ponder)| {
                movement == literal && (literal_ponder.is_none() || literal_ponder == ponder)
            })
        {
            return Err(io::Error::other(format!(
                "expected {expected:?}, got {actual:?}"
            )));
        }
        if expected == LEGAL_BESTMOVE {
            self.legal_best_moves.push(movement.to_owned());
        }
        self.finished_depth = None;
        self.searches.pop_front();
        Ok(())
    }

    fn verify_eligible_root_move(&self, movement: &str) -> io::Result<()> {
        if !self.lost
            && let Some(eligible) = self
                .searches
                .front()
                .and_then(|search| search.eligible_root_moves.as_ref())
            && !(eligible.is_empty() && movement == "0000")
            && !eligible.iter().any(|eligible| eligible == movement)
        {
            return Err(io::Error::other(format!(
                "{movement} is outside the eligible root moves {eligible:?}"
            )));
        }
        Ok(())
    }

    fn verify_bestmove_variation(&self, movement: &str, ponder: Option<&str>) -> io::Result<()> {
        if let Some(finished) = &self.finished_depth
            && let [first, ..] = finished.root_moves.as_slice()
            && first != movement
        {
            return Err(io::Error::other(format!(
                "principal variation starts with {first}, got bestmove {movement}"
            )));
        }
        let required = self
            .finished_depth
            .as_ref()
            .filter(|_| movement != "0000")
            .and_then(|finished| finished.ponder_move.as_deref());
        match (required, ponder) {
            (None, None) => Ok(()),
            (None, Some(ponder)) => {
                Err(io::Error::other(format!("unexpected ponder move {ponder}")))
            }
            (Some(required), None) => {
                Err(io::Error::other(format!("missing ponder move {required}")))
            }
            (Some(required), Some(ponder)) if required != ponder => Err(io::Error::other(format!(
                "variation 1 has ponder move {required}, got {ponder}"
            ))),
            (Some(_), Some(ponder)) => self.verify_ponder_move_legality(movement, ponder),
        }
    }

    fn verify_ponder_move_legality(&self, movement: &str, ponder: &str) -> io::Result<()> {
        let mut position = self.search_position("a ponder move")?.chess;
        let best_move = reference_move(&position, movement)
            .ok_or_else(|| io::Error::other(format!("bestmove {movement} is illegal")))?;
        position.play_unchecked(best_move);
        if reference_move(&position, ponder).is_none() {
            return Err(io::Error::other(format!(
                "ponder move {ponder} is illegal after {movement}"
            )));
        }
        Ok(())
    }

    fn verify_search_info(
        &mut self,
        expected_score: &str,
        info: &SearchInfo<'_>,
    ) -> io::Result<()> {
        // The runner does not know the right score: the tests of `search`
        // compare it with plain minimax, so a score left open must be at a
        // position they cover, with or without a principal variation.
        let depth = info.depth.parse::<u8>().map_err(io::Error::other)?;
        let checked = (1..=REPLAY_DEPTH).contains(&depth);
        if expected_score == "{score}" && checked {
            verify_open_score_is_covered(&self.search_position("{score}")?, depth)?;
        }
        // Every searched record's score has its kind and range checked,
        // whether or not it carries a principal variation (the third review
        // of pull request #238).
        checked_score(info.score)?;
        let Some(full) = &info.full else {
            self.finished_depth = None;
            return Ok(());
        };
        let score = reported_score(info.score, depth)?;
        if !checked {
            verify_mate_reached(info.score, full.pv)?;
        }
        // Searched lines at depths 1 to 4 get the replay of D5, which counts
        // the positions the moves of the position command passed through.
        if checked {
            let position = self.search_position("a principal variation")?;
            let search = self
                .searches
                .front_mut()
                .ok_or_else(|| io::Error::other("no search to replay"))?;
            search.prepare_tables()?;
            let tables_at_root = search.tables.as_ref().map(|tables| {
                (
                    tables,
                    search.eligible_root_moves.as_deref().unwrap_or_default(),
                )
            });
            let horizon = if looks_past_the_horizon() {
                principal_variation::Horizon::LookedPast
            } else {
                principal_variation::Horizon::Stops
            };
            principal_variation::verify_under(
                horizon,
                tables_at_root,
                &position.earlier,
                &position.chess,
                depth,
                score,
                full.pv.split(' '),
            )
            .map_err(io::Error::other)?;
        }
        self.track_variation(depth, full, [info.nodes, full.time, full.nps], score)
    }

    fn track_variation(
        &mut self,
        depth: u8,
        info: &FullSearchInfo<'_>,
        totals: [&str; 3],
        score: i32,
    ) -> io::Result<()> {
        let mut moves = info.pv.split(' ');
        let root_move = moves.next().unwrap_or_default();
        if info.multipv == 1 {
            if self
                .finished_depth
                .as_ref()
                .is_some_and(|last| depth <= last.depth)
            {
                return Err(io::Error::other(format!(
                    "multipv 1 did not start a new finished depth at depth {depth}"
                )));
            }
            self.finished_depth = Some(FinishedDepth {
                depth,
                totals: totals.map(str::to_owned),
                root_moves: vec![root_move.to_owned()],
                ponder_move: moves.next().map(str::to_owned),
                last_score: score,
                consecutive: true,
            });
            return Ok(());
        }
        let finished = self
            .finished_depth
            .as_mut()
            .filter(|last| last.consecutive)
            .ok_or_else(|| io::Error::other("expected a consecutive variation after multipv 1"))?;
        finished.observe(depth, info, totals, root_move, score)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            drop(child.kill());
            drop(child.wait());
        }
    }
}

/// A stand-in for fisher that answers the nth command with the nth batch of
/// lines, for checking the runner itself.
struct FakeEngine<'a> {
    replies: std::collections::VecDeque<Vec<&'a str>>,
    stdout: std::collections::VecDeque<&'a str>,
    started: Instant,
}

impl TranscriptIo for FakeEngine<'_> {
    fn send(&mut self, _: &[u8]) -> io::Result<()> {
        self.stdout
            .extend(self.replies.pop_front().unwrap_or_default());
        Ok(())
    }

    fn close_input(&mut self) {}

    fn now(&self) -> Instant {
        self.started
    }

    fn read_reply(&mut self, _: Instant) -> io::Result<Option<String>> {
        Ok(self.stdout.pop_front().map(str::to_owned))
    }

    fn wait_for_exit(&mut self, _: Duration) -> io::Result<Ending> {
        // The stand-in always exits cleanly.
        Ok(Ending::Code(0))
    }
}

fn run_against_fake(transcript: &str, replies: Vec<Vec<&str>>) -> io::Result<Vec<String>> {
    with_seldepth(false, || {
        run_against_fake_with_allowances(transcript, replies)
    })
}

#[test]
fn searchmoves_checks_bestmove_when_no_depth_finished() -> io::Result<()> {
    // The standard UCI move format ends the list at a pawn promotion or a drop.
    for word in ["a7a8p", "n@f3"] {
        let transcript =
            format!("> go nodes 0 searchmoves E2E4 {word} d2d4\n< bestmove {{legal}}\n! exit\n");
        let Err(error) = run_against_fake(&transcript, vec![vec!["bestmove d2d4"]]) else {
            return Err(io::Error::other(
                "the word after the end of the list was treated as eligible",
            ));
        };
        assert!(
            error
                .to_string()
                .contains("d2d4 is outside the eligible root moves")
        );
    }
    Ok(())
}

fn run_against_fake_with_allowances(
    transcript: &str,
    replies: Vec<Vec<&str>>,
) -> io::Result<Vec<String>> {
    run_transcript("fake", transcript, HANG_TIMEOUT, || {
        Ok(FakeEngine {
            replies: replies.into(),
            stdout: std::collections::VecDeque::new(),
            started: Instant::now(),
        })
    })
}

/// A process that reads one line, writes one info string, then ends with
/// `ending`: a shell command such as `exit 0`.
fn ending_process(ending: &str) -> Command {
    let mut command = Command::new("sh");
    command.args([
        "-c",
        &format!("read -r line; echo 'info string ending'; {ending}"),
    ]);
    command
}

fn run_against_process(transcript: &str, ending: &str) -> io::Result<Vec<String>> {
    run_transcript("process", transcript, HANG_TIMEOUT, || {
        Engine::spawn(&mut ending_process(ending))
    })
}

/// fisher-a2q.1.1: `! fail` and `! exit` are judged on a live process too,
/// through `Engine`'s wait, not only on the scripted runner. A process that
/// writes the info string and exits with status 0 fails a `! fail`
/// transcript; one that exits with 3 passes it and fails a `! exit` one;
/// one ended by a signal fails both. Fails on the copy whose live wait
/// reports every ending as a failed exit, and on the copy that judges
/// `! fail` as `! exit`.
#[test]
fn a_live_process_is_judged_by_how_it_ended() -> io::Result<()> {
    const FAIL: &str = "> setoption name Hash value 0\n< info string ending\n! fail\n";
    const EXIT: &str = "> quit\n< info string ending\n! exit\n";
    run_against_process(FAIL, "exit 3")?;
    run_against_process(EXIT, "exit 0")?;
    let clean = rejection(run_against_process(FAIL, "exit 0"));
    assert!(
        clean.contains("exited cleanly where the transcript expects a failed exit"),
        "status 0 under ! fail: {clean:?}"
    );
    let failed = rejection(run_against_process(EXIT, "exit 3"));
    assert!(
        failed.contains("exited with status 3"),
        "status 3 under ! exit: {failed:?}"
    );
    for transcript in [FAIL, EXIT] {
        let signal = rejection(run_against_process(transcript, "kill -KILL $$"));
        assert!(
            signal.contains("ended by a signal"),
            "a signal under {transcript:?}: {signal:?}"
        );
    }
    Ok(())
}

fn rejection(result: io::Result<Vec<String>>) -> String {
    result
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default()
}

/// `e2e4` and d2d4 have different scores. d2d4 at cp 35 comes first and e2e4 at cp 32
/// second, and the depth-2 line d2d4 d7d5 ends at 0, its own mirror. The runner rejects
/// choosing the second of two tied variations, b2b3 and h2h4 at cp -3 (pesto.py; reference.py
/// `--evaluation=tables` at depth 1).
#[test]
fn checks_every_variation_and_uses_the_first_for_bestmove_under_the_tables() {
    every_variation_and_the_first_for_bestmove(&Variations {
        first: ("d2d4", 35),
        second: ("e2e4", 32),
        depth_two: ("d2d4 d7d5", 0),
    });
    every_variation_and_the_first_for_bestmove(&Variations {
        first: ("b2b3", -3),
        second: ("h2h4", -3),
        depth_two: ("d2d4 d7d5", 0),
    });
}

/// Two depth-1 variations from the starting position, best first, and a
/// depth-2 line, each with its score in centipawns.
struct Variations {
    first: (&'static str, i32),
    second: (&'static str, i32),
    depth_two: (&'static str, i32),
}

fn every_variation_and_the_first_for_bestmove(variations: &Variations) {
    // D5 and the MultiPV section of verification/expectations/README.md.
    let ((first_move, first_cp), (second_move, second_cp)) = (variations.first, variations.second);
    let (depth_two, depth_two_cp) = variations.depth_two;
    let line = |multipv: u8, score: i32, nodes: &str, pv: &str| {
        format!("info depth 1 multipv {multipv} score cp {score} {nodes} pv {pv}")
    };
    let first = line(1, first_cp, "nodes 20 nps 20000 time 1", first_move);
    let second = line(2, second_cp, "nodes 20 nps 20000 time 1", second_move);
    let cases = [
        (
            1,
            2,
            second.clone(),
            format!("bestmove {first_move}"),
            String::new(),
        ),
        (
            1,
            2,
            second.clone(),
            format!("bestmove {second_move}"),
            format!("principal variation starts with {first_move}"),
        ),
        (
            1,
            2,
            line(2, first_cp, "nodes 20 nps 20000 time 1", first_move),
            format!("bestmove {first_move}"),
            "repeated root move".to_owned(),
        ),
        (
            1,
            2,
            line(2, second_cp, "nodes 20 nps 20000 time 1", "e2e5"),
            format!("bestmove {first_move}"),
            "illegal principal variation move".to_owned(),
        ),
        (
            1,
            2,
            line(2, second_cp, "nodes 20 nps 10000 time 2", second_move),
            format!("bestmove {first_move}"),
            "disagree on depth, nodes, time or nps".to_owned(),
        ),
        (
            1,
            2,
            line(2, second_cp, "nodes 21 nps 21000 time 1", second_move),
            format!("bestmove {first_move}"),
            "disagree on depth, nodes, time or nps".to_owned(),
        ),
        (
            2,
            2,
            format!(
                "info depth 2 multipv 2 score cp {depth_two_cp} nodes 20 nps 20000 time 1 pv {depth_two}"
            ),
            format!("bestmove {first_move}"),
            "disagree on depth, nodes, time or nps".to_owned(),
        ),
        (
            1,
            3,
            format!(
                "info depth 1 multipv 3 score cp {second_cp} nodes 20 nps 20000 time 1 pv {second_move}"
            ),
            format!("bestmove {first_move}"),
            "expected multipv 2".to_owned(),
        ),
    ];
    for (depth, multipv, other, bestmove, error) in cases {
        let other_cp = other
            .split(" score cp ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .unwrap_or_default();
        let transcript = format!(
            "> go depth 1\n< {first}\n\
             < info depth {depth} multipv {multipv} score cp {other_cp} nodes {{nodes}} nps {{nps}} time {{time}} pv {{pv}}\n\
             < bestmove {{legal}}\n! exit\n"
        );
        let result = run_against_fake(
            &transcript,
            vec![vec![first.as_str(), other.as_str(), bestmove.as_str()]],
        );
        if error.is_empty() {
            assert!(result.is_ok(), "{result:?}");
        } else {
            let rejected = rejection(result);
            assert!(rejected.contains(&error), "{rejected:?}");
        }
    }
}

#[test]
fn bestmove_uses_the_documented_spelling() {
    for line in [
        "bestmove e2e4 ponder",
        "bestmove e2e4 ponder 0000",
        "bestmove e2e4 ponder e7e5 d7d5",
        "bestmove  e2e4",
        "bestmove e2e4  ponder e7e5",
        "bestmove e2e4 ponder e7e5 ",
    ] {
        let error = rejection(run_against_fake(
            "> go depth 0\n< bestmove e2e4\n! exit\n",
            vec![vec![line]],
        ));
        assert!(error.contains("invalid bestmove"), "{error:?}");
    }
}

/// `e2e4` e7e5 ends at 0, its own mirror, and e2e4 d7d5 at -3 (pesto.py).
#[test]
fn bestmove_comparison_uses_only_the_best_move_under_the_tables() -> io::Result<()> {
    bestmove_comparison([("e7e5", 0), ("d7d5", -3)])
}

fn bestmove_comparison(ponders: [(&str, i32); 2]) -> io::Result<()> {
    for (ponder, score) in ponders {
        let info = format!(
            "info depth 2 multipv 1 score cp {score} nodes 1 nps 1000 time 1 pv e2e4 {ponder}"
        );
        let bestmove = format!("bestmove e2e4 ponder {ponder}");
        let transcript = format!(
            "> go depth 2\n< info depth 2 multipv 1 score cp {score} nodes 1 nps 1000 time 1 pv {{pv}}\n< bestmove {{legal}}\n! exit\n"
        );
        let moves = run_against_fake(&transcript, vec![vec![&info, &bestmove]])?;
        assert_eq!(moves, ["e2e4"]);
    }
    Ok(())
}

/// `e2e4` d7d5 e4d5 ends at 95 and d2d4 d7d5 g1f3 at 36 (pesto.py).
#[test]
fn rejects_variations_in_the_wrong_score_order_under_the_tables() {
    variations_in_the_wrong_score_order([95, 36]);
}

fn variations_in_the_wrong_score_order([capture, quiet]: [i32; 2]) {
    // D13 ranks the scores. Both starting-position variations pass D5:
    // exd5 wins a pawn, and the line ending Nf3 leaves material equal.
    let transcript = "> go depth 3\n\
                      < info depth 3 multipv 1 score {score} nodes 60 nps 60000 time 1 pv {pv}\n\
                      < info depth 3 multipv 2 score {score} nodes 60 nps 60000 time 1 pv {pv}\n\
                      < bestmove {legal}\n! exit\n";
    let ordered = run_against_fake(
        transcript,
        vec![vec![
            &format!(
                "info depth 3 multipv 1 score cp {capture} nodes 60 nps 60000 time 1 pv e2e4 d7d5 e4d5"
            ),
            &format!(
                "info depth 3 multipv 2 score cp {quiet} nodes 60 nps 60000 time 1 pv d2d4 d7d5 g1f3"
            ),
            "bestmove e2e4 ponder d7d5",
        ]],
    );
    assert!(ordered.is_ok(), "{ordered:?}");

    let reversed = run_against_fake(
        transcript,
        vec![vec![
            &format!(
                "info depth 3 multipv 1 score cp {quiet} nodes 60 nps 60000 time 1 pv d2d4 d7d5 g1f3"
            ),
            &format!(
                "info depth 3 multipv 2 score cp {capture} nodes 60 nps 60000 time 1 pv e2e4 d7d5 e4d5"
            ),
            "bestmove d2d4 ponder d7d5",
        ]],
    );
    let error = rejection(reversed);
    assert!(
        error.contains("variations are out of score order at depth 3"),
        "{error:?}"
    );
}

// k7/8/8/8/8/8/8/K7 w is legal and missing from verification/fixtures/open-scores.txt.
// 7k/8/5K1Q/8/8/8/8/8 b is listed there.

#[test]
fn open_score_without_a_variation_must_be_covered() {
    let transcript = |position: &str| {
        format!(
            "> position {position}\n> go depth 4\n\
             < info depth 4 score {{score}} nodes {{nodes}}\n< bestmove a1a2\n! exit\n"
        )
    };
    let replies = || {
        vec![
            vec![],
            vec!["info depth 4 score cp 0 nodes 99", "bestmove a1a2"],
        ]
    };
    let error = rejection(run_against_fake(
        &transcript("fen k7/8/8/8/8/8/8/K7 w - - 0 1"),
        replies(),
    ));
    assert!(error.contains("not compared with plain minimax"), "{error}");
    assert!(run_against_fake(&transcript("fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1"), replies()).is_ok());
}

#[test]
fn repeated_open_score_without_a_variation_must_be_covered() {
    let transcript = "> position fen k7/8/8/8/8/8/8/K7 w - - 0 1\n> go depth 2\n\
                      <* info depth {depth} score {score} nodes {nodes}\n\
                      < bestmove a1a2\n! exit\n";
    let replies = vec![
        vec![],
        vec![
            "info depth 1 score cp 0 nodes 3",
            "info depth 2 score cp 0 nodes 12",
            "bestmove a1a2",
        ],
    ];
    let error = rejection(run_against_fake(transcript, replies));
    assert!(error.contains("not compared with plain minimax"), "{error}");
}

#[test]
fn short_fens_are_set_up_as_uci_sets_them_up() {
    // Before the short FEN, the runner tracks the listed starting position.
    let transcript = |fen: &str| {
        format!(
            "> position startpos\n> position fen {fen}\n> go depth 4\n\
             < info depth 4 score {{score}} nodes {{nodes}}\n< bestmove a1a2\n! exit\n"
        )
    };
    let replies = || {
        vec![
            vec![],
            vec![],
            vec!["info depth 4 score cp 0 nodes 99", "bestmove a1a2"],
        ]
    };
    for fen in ["k7/8/8/8/8/8/8/K7 w - -", "k7/8/8/8/8/8/8/K7 w - - 0"] {
        let error = rejection(run_against_fake(&transcript(fen), replies()));
        // The missing halfmove clock is 0 and the missing fullmove number is 1.
        assert!(
            error.contains("from k7/8/8/8/8/8/8/K7 w - - 0 1 is not compared"),
            "{fen}: {error}"
        );
    }
    assert!(run_against_fake(&transcript("7k/8/5K1Q/8/8/8/8/8 b - -"), replies()).is_ok());
}

#[test]
fn a_record_with_a_cr_sends_two_commands() {
    // `uci` ends a line at CR, so this record sends `ucinewgame` and then a
    // position: the starting position with a halfmove clock of 1, which
    // verification/fixtures/open-scores.txt does not list.
    let transcript = |clock: &str| {
        format!(
            "> ucinewgame\\rposition fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR \
             w KQkq - {clock} 1\n> go depth 4\n< info depth 4 score {{score}} nodes {{nodes}}\n\
             < bestmove a2a3\n! exit\n"
        )
    };
    let replies = || {
        vec![
            vec![],
            vec!["info depth 4 score cp 0 nodes 99", "bestmove a2a3"],
        ]
    };
    let error = rejection(run_against_fake(&transcript("1"), replies()));
    assert!(
        error.contains("RNBQKBNR w KQkq - 1 1 is not compared"),
        "{error}"
    );
    assert!(run_against_fake(&transcript("0"), replies()).is_ok());
}

#[test]
fn a_stopped_search_reports_on_its_own_position() {
    // After stop, fisher finishes the search before it reads the next
    // position, but the search's last report can still be unread.
    let transcript = |searched: &str, next: &str, bestmove: &str| {
        format!(
            "> position fen {searched}\n> go infinite\n> stop\n> position fen {next}\n\
             < info depth 4 score {{score}} nodes {{nodes}}\n< bestmove {bestmove}\n! exit\n"
        )
    };
    let replies = |bestmove| {
        vec![
            vec![],
            vec![],
            vec!["info depth 4 score cp 0 nodes 9", bestmove],
            vec![],
        ]
    };
    let unlisted = "k7/8/8/8/8/8/8/K7 w - - 0 1";
    let listed = "7k/8/5K1Q/8/8/8/8/8 b - - 0 1";
    let error = rejection(run_against_fake(
        &transcript(unlisted, listed, "a1a2"),
        replies("bestmove a1a2"),
    ));
    assert!(error.contains("from k7/8/8/8/8/8/8/K7 w"), "{error}");
    assert!(
        run_against_fake(
            &transcript(listed, unlisted, "h8g8"),
            replies("bestmove h8g8")
        )
        .is_ok()
    );
}

#[test]
fn the_runner_sets_up_the_fens_fisher_accepts() {
    // Expected verdicts from the rules reader and the UCI FEN handling.
    let board = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";
    let cases = [
        (format!("{board} w KQkq - 0 1"), true),
        (format!("{board} w KQkq -"), true),
        (format!("{board} w KQkq - 0"), true),
        (format!("{board} w qkQK - 01 1"), true),
        (format!("{board} w KQkq - 99999999999 1"), true),
        // seven-queens-8-pawns-over in verification/expectations/fen-verdicts/verdicts.tsv.
        ("k7/8/8/8/8/8/PPPPPPPP/QQQQQQQK w - - 0 1".to_owned(), false),
        ("4k3/8/3N1N2/8/8/8/8/4K3 b - - 0 1".to_owned(), true),
        (format!("{board} w KQkq - 0 0"), false),
        (format!("{board} w KQkq - +1 1"), false),
        // fisher-4h7 accepts only the complete fields KK and H as K.
        (format!("{board} w KK - 0 1"), true),
        (format!("{board} w KKK - 0 1"), false),
        (format!("{board} w HAha - 0 1"), false),
        (format!("{board} W KQkq - 0 1"), false),
        // aii-seven-fields-plus-signs and aii-three-fields-startpos-board.
        (format!("{board} w KQkq - 0 1 +3+3"), true),
        (format!("{board} w KQkq"), true),
        (format!("{board} w KQkq e3 0 1"), false),
        (
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBN~ w Qkq - 0 1".to_owned(),
            false,
        ),
        (
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR[] w KQkq - 0 1".to_owned(),
            false,
        ),
    ];
    for (fen, accepted) in cases {
        let command = format!("fen {fen}");
        assert_eq!(
            reference_position(command_tokens(&command)).is_ok(),
            accepted,
            "{fen}"
        );
    }
}

#[test]
fn the_runner_matches_staged_fen_verdicts() -> Result<(), String> {
    let verdicts = include_str!("../../../verification/expectations/fen-verdicts/verdicts.tsv");
    for line in verdicts.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        let [id, verdict, _rule, fen] = fields.as_slice() else {
            return Err(format!("malformed FEN verdict: {line}"));
        };
        let expected = match *verdict {
            "accept" => true,
            "reject" => false,
            _ => return Err(format!("unknown FEN verdict: {line}")),
        };
        assert_eq!(Tracked::from_fen(fen).is_ok(), expected, "{id}: {fen}");
    }
    Ok(())
}

const FEN_PILOT_COMMANDS: &str =
    include_str!("../../../verification/expectations/fen-pilot/commands.tsv");

#[test]
fn the_runner_matches_staged_fen_pilot_commands() -> Result<(), String> {
    // aii-three-fields-castling in verification/expectations/fen-pilot/commands.tsv.
    let previous_fen = "4k2r/8/8/8/8/8/8/4K2R w K - 0 1";
    let setup = format!("position fen {previous_fen}");
    let mut mismatches = Vec::new();
    for line in FEN_PILOT_COMMANDS
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, _ticket, verdict, _source, command, fen] = fields.as_slice() else {
            return Err(format!("malformed FEN pilot command: {line}"));
        };
        let command = command.replace("\\t", "\t");
        let mut tokens = command_tokens(&command);
        assert_eq!(reference_command(&mut tokens), Some("position"), "{id}");
        let actual = reference_position(tokens).map(|position| position.fen());
        match *verdict {
            "accept" => {
                if actual.as_deref() != Ok(*fen) {
                    mismatches.push(format!("{id}: expected accept {fen}, got {actual:?}"));
                }
            }
            "reject" => {
                let mut runner = Session::new(
                    FakeEngine {
                        replies: VecDeque::new(),
                        stdout: VecDeque::new(),
                        started: Instant::now(),
                    },
                    HANG_TIMEOUT,
                );
                runner.track_line(setup.as_bytes());
                assert_eq!(
                    runner.position.as_ref().map(Tracked::fen).as_deref(),
                    Some(previous_fen),
                    "{id}: earlier position"
                );
                runner.track_line(command.as_bytes());
                let retained = runner.position.as_ref().map(Tracked::fen);
                if actual.is_ok() || retained.as_deref() != Some(previous_fen) {
                    mismatches.push(format!(
                        "{id}: expected reject and retain {previous_fen}, got {actual:?} and {retained:?}"
                    ));
                }
            }
            _ => return Err(format!("unknown FEN pilot verdict: {line}")),
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    Ok(())
}

#[test]
fn the_runner_rejects_invalid_fen_boards() {
    // Stockfish 19 verdicts recorded in verification/expectations for fisher-2ou.
    for (fen, accepted) in [
        ("4k3/8/8/8/8/8/8/4K2R~ w K - 0 1", false),
        ("4k3/8/8/8/8/8/8/R~3K3 w Q - 0 1", false),
        ("4k3/8/8/8/8/P7/PPPPPPPP/4K2R w K - 0 1", false),
        ("4k3/pppppppp/p7/8/8/8/8/4K3 b - - 0 1", false),
        ("4k3/8/8/8/8/8/PPPPPPPP/4K2R w K - 0 1", true),
    ] {
        assert_eq!(Tracked::from_fen(fen).is_ok(), accepted, "{fen}");
    }
}

#[test]
fn the_runner_uses_stockfish_whitespace() {
    for (line, expected) in [
        ("isready\u{a0}x", None),
        ("isready\tx", Some("x")),
        ("isready\tisready", Some("isready")),
        ("isready\x0bx", Some("x")),
        ("isready\x0bisready", Some("isready")),
    ] {
        let mut tokens = command_tokens(line);
        assert_eq!(
            reference_command(&mut tokens),
            expected.map(|_| "isready"),
            "{line:?}"
        );
        assert_eq!(tokens.next(), expected, "{line:?}");
        assert_eq!(tokens.next(), None, "{line:?}");
    }
}

/// At depth 1 from the starting position g1f3 alone is best at cp 36 and d2d4 second at cp 35
/// (reference.py `--past-the-horizon --evaluation=tables`).
#[test]
fn multipv_setoption_uses_stockfish_whitespace_under_the_tables() -> io::Result<()> {
    multipv_setoption_whitespace([36, 35])
}

fn multipv_setoption_whitespace([first, second]: [i32; 2]) -> io::Result<()> {
    // option-values.uci requires a diagnostic and retains the setting
    // when a declared option receives a malformed value.
    for (name, separator, value) in [
        ("space", " ", "2"),
        ("tab", "\t", "2"),
        ("vertical-tab", "\x0b", "2"),
        ("no-break-space", " ", "\u{a0}2"),
    ] {
        let command = format!("setoption name MultiPV value{separator}{value}");
        let mut tokens = command_tokens(&command);
        assert_eq!(reference_command(&mut tokens), Some("setoption"), "{name}");
        assert!(tokens.eq(["name", "MultiPV", "value", value]), "{name}");

        let (diagnostic, second_variation) = if value == "2" {
            (
                "",
                format!(
                    "< info depth 1 multipv 2 score cp {second} nodes {{nodes}} nps {{nps}} time {{time}} pv {{pv}}\n"
                ),
            )
        } else {
            ("< info string {message:MultiPV}\n", String::new())
        };
        let transcript = format!(
            "> {command}\n> isready\n{diagnostic}< readyok\n> go depth 1\n\
             < info depth 1 multipv 1 score cp {first} nodes {{nodes}} nps {{nps}} time {{time}} pv {{pv}}\n\
             {second_variation}< bestmove {{legal}}\n> quit\n! exit\n"
        );
        run_transcript(name, &transcript, HANG_TIMEOUT, Engine::start)?;
        run_transcript(name, &transcript, HANG_TIMEOUT, Engine::start_exact)?;
    }
    Ok(())
}

#[test]
fn the_runner_keeps_the_position_after_a_joined_en_passant_field() {
    let mut runner = Session::new(
        FakeEngine {
            replies: VecDeque::new(),
            stdout: VecDeque::new(),
            started: Instant::now(),
        },
        HANG_TIMEOUT,
    );
    for fen in [
        "4k3/8/8/8/8/8/8/4K2R w K -\u{a0}0 1",
        "4k3/8/8/8/8/8/8/4K2R w K -\u{a0}7 42",
    ] {
        runner.track_input(format!("position fen {fen}\n").as_bytes());
        assert_eq!(
            runner.position.as_ref().map(Tracked::fen).as_deref(),
            Some(Tracked::STARTING),
            "{fen:?}"
        );
        assert!(
            reference_position(command_tokens(&format!("fen {fen}")))
                .is_err_and(|error| error.ends_with("invalid en passant square")),
            "{fen:?}"
        );
    }
}

#[test]
fn the_runner_tracks_kingside_castling_spellings() -> Result<(), String> {
    // Stockfish 19 printed these positions for all three fields in fisher-4h7.
    for field in ["K", "KK", "H"] {
        let bare = format!("fen 4k3/8/8/8/8/8/8/4K2R w {field} - 0 1");
        let position = reference_position(command_tokens(&bare))?;
        assert_eq!(position.fen(), "4k3/8/8/8/8/8/8/4K2R w K - 0 1");
        assert_eq!(position.chess.legal_moves().len(), 15);

        let castle = format!("{bare} moves e1g1");
        let position = reference_position(command_tokens(&castle))?;
        assert_eq!(position.fen(), "4k3/8/8/8/8/8/8/5RK1 b - - 1 1");
    }
    Ok(())
}

/// `h8g8`, the one legal move, scores cp -1022 at depth 1 (reference.py `--past-the-horizon
/// --evaluation=tables`).
#[test]
fn the_runner_keeps_the_position_after_a_malformed_fen_with_a_castling_alias_under_the_tables()
-> io::Result<()> {
    position_kept_after_a_castling_alias(-1022)
}

fn position_kept_after_a_castling_alias(score: i32) -> io::Result<()> {
    for (field, castling_error) in [
        ("KK", "castling rights must not contain duplicates"),
        ("H", "castling rights must use K, Q, k, q, or -"),
    ] {
        for (fen, diagnostic) in [
            (
                format!("4k3/8/8/8/8/8/8/4K2R w {field} z9 0 1"),
                "invalid en passant square",
            ),
            (
                format!("4k3/8/8/8/8/8/8/4K2R w {field} - x 1"),
                "halfmove clock must be an unsigned decimal integer",
            ),
            (
                format!("4k3/8/8/8/8/8/8/4K2R w {field} - 0 0"),
                "fullmove number must be a positive decimal integer",
            ),
            (
                format!("4k3/8/8/8/8/8/8/4K3 w {field} - 0 1"),
                castling_error,
            ),
            (
                format!("4k3/8/8/8/8/8/8/3K3R w {field} - 0 1"),
                castling_error,
            ),
        ] {
            assert!(
                reference_position(command_tokens(&format!("fen {fen}"))).is_err(),
                "{fen}"
            );
            let transcript = format!(
                "> position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\n\
                 > position fen {fen}\n> isready\n\
                 < info string position rejected: invalid FEN: {diagnostic}\n< readyok\n\
                 > go depth 1\n\
                 < info depth 1 multipv 1 score cp {score} nodes 1 nps {{nps}} time {{time}} pv h8g8\n\
                 < bestmove {{legal}}\n> quit\n! exit\n"
            );
            run_transcript(&fen, &transcript, HANG_TIMEOUT, Engine::start)?;
            run_transcript(&fen, &transcript, HANG_TIMEOUT, Engine::start_exact)?;
        }
    }
    Ok(())
}

#[test]
fn a_position_fisher_rejects_leaves_the_position_in_place() {
    // The last rank of the rejected FEN has seven files.
    let transcript = "> position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\n\
                      > position fen k7/8/8/8/8/8/8/K6 w - - 0 1\n\
                      < info string {message:eight files}\n> go depth 4\n\
                      < info depth 4 score {score} nodes {nodes}\n< bestmove h8g8\n! exit\n";
    let replies = vec![
        vec![],
        vec!["info string position rejected: invalid FEN: eight files"],
        vec!["info depth 4 score mate -1 nodes 99", "bestmove h8g8"],
    ];
    assert!(run_against_fake(transcript, replies).is_ok());
}

/// `e2e4` scores cp 32 at depth 1 (pesto.py).
#[test]
fn a_command_sent_during_a_finite_search_makes_the_position_unknown_under_the_tables() {
    command_during_a_finite_search(32);
}

fn command_during_a_finite_search(e4: i32) {
    // fisher may have finished depth 1 and accepted the position, or not.
    let transcript = |score: &str| {
        format!(
            "> go depth 1\n> position startpos\n\
             < info depth 1 multipv 1 score cp {e4} nodes 20 nps 20000 time 1 pv e2e4\n\
             < bestmove e2e4\n> go depth 4\n< info depth 4 score {score} nodes {{nodes}}\n\
             < bestmove e2e4\n! exit\n"
        )
    };
    let depth_one =
        format!("info depth 1 multipv 1 score cp {e4} nodes 20 nps 20000 time 1 pv e2e4");
    let replies = || {
        vec![
            vec![depth_one.as_str(), "bestmove e2e4"],
            vec![],
            vec!["info depth 4 score cp 0 nodes 99", "bestmove e2e4"],
        ]
    };
    let error = rejection(run_against_fake(&transcript("{score}"), replies()));
    assert!(
        error.contains("{score} from a search whose position"),
        "{error}"
    );
    assert!(error.contains("Read bestmove before sending it"), "{error}");
    assert!(run_against_fake(&transcript("cp 0"), replies()).is_ok());
}

#[test]
fn a_go_sent_during_a_finite_search_leaves_every_later_position_unknown() {
    // fisher may have started the second search, or rejected it.
    let transcript = "> go depth 1\n> go depth 1\n< bestmove e2e4\n> position startpos\n\
                      > go depth 4\n< info depth 4 score {score} nodes {nodes}\n\
                      < bestmove e2e4\n! exit\n";
    let replies = vec![
        vec!["bestmove e2e4"],
        vec![],
        vec![],
        vec!["info depth 4 score cp 0 nodes 99", "bestmove e2e4"],
    ];
    let error = rejection(run_against_fake(transcript, replies));
    assert!(
        error.contains("{score} from a search whose position"),
        "{error}"
    );
}

#[test]
fn fisher_rejects_position_and_go_during_an_infinite_search() {
    // Until stop, an infinite search keeps fisher busy, whatever comes next.
    for (next, replies) in [
        (
            "isready\n< info string {message:waiting for stop}\n< readyok",
            vec!["readyok"],
        ),
        (
            "ucinewgame\n< info string {message:waiting for stop}",
            vec![],
        ),
        ("\n< info string {message:waiting for stop}", vec![]),
        (
            "position startpos\\r\\r\n< info string {message:waiting for stop}\n\
             < info string {message:waiting for stop}",
            vec!["info string position rejected: waiting for stop"],
        ),
        (
            "go depth 4\n< info string {message:waiting for stop}\n\
          < info string {message:waiting for stop}",
            vec!["info string go rejected: waiting for stop"],
        ),
    ] {
        let transcript = format!(
            "> go infinite\n> position fen k7/8/8/8/8/8/8/K7 w - - 0 1\n> {next}\n\
             > stop\n< bestmove e2e4\n> go depth 4\n\
             < info depth 4 score {{score}} nodes {{nodes}}\n< bestmove e2e4\n! exit\n"
        );
        let replies = vec![
            vec![],
            vec!["info string position rejected: waiting for stop"],
            replies,
            vec!["bestmove e2e4"],
            vec!["info depth 4 score cp 0 nodes 99", "bestmove e2e4"],
        ];
        // The starting position stays, and verification/fixtures/open-scores.txt lists it.
        let result = run_against_fake(&transcript, replies);
        assert!(result.is_ok(), "{next}: {result:?}");
    }
    let eof = "> go infinite\n> position fen k7/8/8/8/8/8/8/K7 w - - 0 1\n\
               < info string {message:waiting for stop}\n! eof\n< bestmove e2e4\n! exit\n";
    let replies = vec![
        vec![],
        vec![
            "info string position rejected: waiting for stop",
            "bestmove e2e4",
        ],
    ];
    assert!(run_against_fake(eof, replies).is_ok());
}

#[test]
fn the_runner_tracks_which_commands_pondering_rejects() {
    for (go, hit) in [("go ponder", ""), ("go ponder infinite", "> ponderhit\n")] {
        let transcript = format!(
            "> {go}\n{hit}> position startpos moves e2e4\n> go depth 1\n\
             > stop\n< bestmove {{legal}}\n> go depth 1\n< bestmove {{legal}}\n! exit\n"
        );
        let mut replies = vec![vec![]];
        if !hit.is_empty() {
            replies.push(vec![]);
        }
        replies.extend([vec![], vec![], vec!["bestmove e2e4"], vec!["bestmove e2e4"]]);
        assert!(run_against_fake(&transcript, replies).is_ok(), "{go} {hit}");
    }
}

#[test]
fn the_runner_loses_certainty_after_ponderhit_without_infinite() {
    let transcript = "> go ponder\n> ponderhit\n> go depth 1\n< bestmove {legal}\n! exit\n";
    let replies = vec![vec![], vec![], vec!["bestmove e2e4"]];
    let error = rejection(run_against_fake(transcript, replies));
    assert!(error.contains("position the runner cannot know"), "{error}");
}

#[test]
fn nothing_after_quit_is_read() {
    let replies = vec![vec![]];
    assert!(run_against_fake("> quit\\rposition rubbish\n! exit\n", replies).is_ok());
}

#[test]
fn move_counters_keep_fisher_s_range() -> Result<(), String> {
    let fields: Vec<_> = FEN_PILOT_COMMANDS
        .lines()
        .find(|line| line.starts_with("ec3-fullmove-2-32\t"))
        .ok_or("missing ec3-fullmove-2-32")?
        .split('\t')
        .collect();
    let [_, _, "accept", _, command, fen] = fields.as_slice() else {
        return Err("malformed ec3-fullmove-2-32".to_owned());
    };
    let mut tokens = command_tokens(command);
    assert_eq!(reference_command(&mut tokens), Some("position"));
    let position = reference_position(tokens)?;
    assert_eq!(position.fen(), *fen);
    let error = rejection(run_against_fake(
        &format!(
            "> {command}\n> go depth 4\n< info depth 4 score {{score}} nodes {{nodes}}\n\
             < bestmove e2e4\n! exit\n"
        ),
        vec![
            vec![],
            vec!["info depth 4 score cp 0 nodes 99", "bestmove e2e4"],
        ],
    ));
    let fields: Vec<_> = fen.split(' ').skip(3).collect();
    assert!(
        error.contains(&format!("{} is not compared", fields.join(" "))),
        "{error}"
    );
    Ok(())
}

#[test]
fn a_rejected_go_loses_attribution_for_the_rest_of_the_session() {
    // fisher rejects the second go, so it never gets a bestmove. Neither stop
    // nor a fresh position restores which search later output belongs to:
    // the last search has the queen on h5, which open-scores.txt does not
    // list.
    let transcript = "> position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\n\
                      > go depth 0\\rgo depth 0\n< info string {message:waiting for stop}\n\
                      < bestmove h8g8\n> stop\n> position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\n\
                      > go depth 0\n< bestmove h8g8\n> stop\n\
                      > position fen 7k/8/5K2/7Q/8/8/8/8 b - - 0 1\n> go depth 1\n\
                      < info depth 1 multipv 1 score {score} nodes 1 nps {nps} time {time} pv h8g8\n\
                      < bestmove {legal}\n> quit\n! exit\n";
    let replies = vec![
        vec![],
        vec!["info string go rejected: waiting for stop", "bestmove h8g8"],
        vec![],
        vec![],
        vec!["bestmove h8g8"],
        vec![],
        vec![],
        vec![
            "info depth 1 multipv 1 score cp -900 nodes 1 nps 1000 time 1 pv h8g8",
            "bestmove h8g8",
        ],
        vec![],
    ];
    let error = rejection(run_against_fake(transcript, replies));
    assert!(error.contains("from a search whose position"), "{error}");
}

// No move in this starting-position line captures a piece, so material
// stays level. The evaluation can still change from one prefix to the next.
const QUIET_VARIATION: [&str; 4] = ["e2e4", "e7e5", "g1f3", "b8c6"];

const QUIET_VARIATION_SCORES_UNDER_THE_TABLES: [i32; 4] = [32, 0, 36, 3];

fn replay_startpos_line(variation: &[&str], score: i32) -> io::Result<Vec<String>> {
    replay_line(
        "startpos",
        variation.len(),
        &format!("cp {score}"),
        variation,
    )
}

fn replay_line(
    position: &str,
    depth: usize,
    score: &str,
    variation: &[&str],
) -> io::Result<Vec<String>> {
    let info = format!(
        "info depth {depth} multipv 1 score {score} nodes 1 nps 1000 time 1 pv {}",
        variation.join(" ")
    );
    let first = variation
        .first()
        .ok_or_else(|| io::Error::other("missing first move of the variation"))?;
    let mut bestmove = format!("bestmove {first}");
    if let Some(ponder) = variation.get(1) {
        bestmove = format!("{bestmove} ponder {ponder}");
    }
    let transcript =
        format!("> position {position}\n> go depth {depth}\n< {info}\n< {bestmove}\n! exit\n");
    run_against_fake(&transcript, vec![vec![], vec![&info, &bestmove]])
}

#[test]
fn rejects_illegal_principal_variation_moves_at_depths_one_to_four() {
    for depth in 1..=QUIET_VARIATION.len() {
        // The pawn on a2 cannot advance three squares.
        let variation: Vec<_> = QUIET_VARIATION
            .into_iter()
            .take(depth - 1)
            .chain(["a2a5"])
            .collect();
        let error = rejection(replay_startpos_line(&variation, 0));
        let expected = format!(
            "illegal principal variation move a2a5 after {} plies",
            depth - 1
        );
        assert!(
            error.contains(&expected),
            "depth {depth}: expected {expected:?}, got {error:?}"
        );
    }
}

#[test]
fn rejects_principal_variation_score_mismatches_at_depths_one_to_four_under_the_tables()
-> io::Result<()> {
    score_mismatches_at_depths_one_to_four(QUIET_VARIATION_SCORES_UNDER_THE_TABLES, "evaluation")
}

fn score_mismatches_at_depths_one_to_four(scores: [i32; 4], name: &str) -> io::Result<()> {
    let mut variation = Vec::new();
    for movement in QUIET_VARIATION {
        variation.push(movement);
        let depth = variation.len();
        let score = *scores
            .get(depth - 1)
            .ok_or_else(|| io::Error::other("no score for the depth"))?;
        replay_startpos_line(&variation, score)?;
        let error = rejection(replay_startpos_line(&variation, score + 100));
        let expected = format!(
            "principal variation ends with {name} {score}, not the score {}",
            score + 100
        );
        assert!(
            error.contains(&expected),
            "depth {depth}: expected a mismatch, got {error:?}"
        );
    }
    Ok(())
}

const WHITE_MATE_ROOT: &str = "fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1";
const BLACK_MATE_ROOT: &str = "fen 6k1/5ppp/8/8/8/8/8/R5K1 b - - 0 1";
const WHITE_MATE_LINE: [&str; 1] = ["a1a8"];
const BLACK_MATE_LINE: [&str; 2] = ["g8h8", "a1a8"];

fn reference_line_end(position: &str, variation: &[&str]) -> io::Result<Chess> {
    let mut chess = reference_position(position.split_ascii_whitespace())
        .map_err(io::Error::other)?
        .chess;
    for movement in variation {
        let legal = reference_move(&chess, movement)
            .ok_or_else(|| io::Error::other(format!("illegal reference move {movement}")))?;
        chess.play_unchecked(legal);
    }
    Ok(chess)
}

fn assert_replay_rejection(result: io::Result<Vec<String>>, depth: usize, expected: &str) {
    let error = rejection(result);
    assert!(
        error.contains(expected),
        "depth {depth}: expected {expected:?}, got {error:?}"
    );
}

#[test]
fn rejects_short_nonterminal_variations_under_the_tables() -> io::Result<()> {
    short_nonterminal_variations(QUIET_VARIATION_SCORES_UNDER_THE_TABLES)
}

fn short_nonterminal_variations(scores: [i32; 4]) -> io::Result<()> {
    let short = ["e2e4"];
    assert!(
        !reference_line_end("startpos", &short)?
            .legal_moves()
            .is_empty()
    );
    let mut full = short.to_vec();
    for movement in QUIET_VARIATION.into_iter().skip(1) {
        full.push(movement);
        let depth = full.len();
        let score = format!(
            "cp {}",
            scores
                .get(depth - 1)
                .ok_or_else(|| io::Error::other("no score for the depth"))?
        );
        replay_line("startpos", depth, &score, &full)?;
        assert_replay_rejection(
            replay_line("startpos", depth, &score, &short),
            depth,
            &format!("principal variation expected {depth} plies, got 1"),
        );
    }
    Ok(())
}

#[test]
fn rejects_variations_longer_than_the_depth_under_the_tables() -> io::Result<()> {
    variations_longer_than_the_depth(QUIET_VARIATION_SCORES_UNDER_THE_TABLES)
}

fn variations_longer_than_the_depth(scores: [i32; 4]) -> io::Result<()> {
    // The replay of a search that stops at the horizon (fisher-esh.2).
    with_horizon(false, || {
        let mut variation = Vec::new();
        for movement in QUIET_VARIATION.into_iter().chain(["f1b5"]) {
            variation.push(movement);
            let length = variation.len();
            reference_line_end("startpos", &variation)?;
            if length > 1 {
                let depth = length - 1;
                // A literal response reaches replay even when its length would
                // disqualify it from the searched info allowance.
                assert_replay_rejection(
                    replay_line("startpos", depth, "cp 0", &variation),
                    depth,
                    &format!("principal variation exceeds depth {depth}"),
                );
            }
            if length <= usize::from(REPLAY_DEPTH) {
                let score = scores
                    .get(length - 1)
                    .ok_or_else(|| io::Error::other("no score for the length"))?;
                replay_startpos_line(&variation, *score)?;
            }
        }
        Ok(())
    })
}

#[test]
fn rejects_wrong_mate_distance() -> io::Result<()> {
    assert!(reference_line_end(WHITE_MATE_ROOT, &WHITE_MATE_LINE)?.is_checkmate());
    assert!(reference_line_end(BLACK_MATE_ROOT, &BLACK_MATE_LINE)?.is_checkmate());
    for (root, variation, correct, wrong, distance, depths) in [
        (
            WHITE_MATE_ROOT,
            WHITE_MATE_LINE.as_slice(),
            "mate 1",
            "mate 2",
            3,
            3..=4,
        ),
        (
            BLACK_MATE_ROOT,
            BLACK_MATE_LINE.as_slice(),
            "mate -1",
            "mate -2",
            4,
            4..=4,
        ),
    ] {
        let plies = variation.len();
        for depth in depths {
            replay_line(root, depth, correct, variation)?;
            assert_replay_rejection(
                replay_line(root, depth, wrong, variation),
                depth,
                &format!("principal variation expected {distance} plies, got {plies}"),
            );
        }
    }
    let delayed_mate = ["a1a2", "g8h8", "a2a8"];
    assert!(reference_line_end(WHITE_MATE_ROOT, &delayed_mate)?.is_checkmate());
    replay_line(WHITE_MATE_ROOT, 4, "mate 2", &delayed_mate)?;
    assert_replay_rejection(
        replay_line(WHITE_MATE_ROOT, 4, "mate 1", &delayed_mate),
        4,
        "principal variation expected 1 plies, got 3",
    );
    Ok(())
}

#[test]
fn rejects_wrong_mate_sign() -> io::Result<()> {
    for (root, variation, correct, wrong, depths) in [
        (
            WHITE_MATE_ROOT,
            WHITE_MATE_LINE.as_slice(),
            "mate 1",
            "mate -1",
            2..=4,
        ),
        (
            BLACK_MATE_ROOT,
            BLACK_MATE_LINE.as_slice(),
            "mate -1",
            "mate 1",
            3..=4,
        ),
    ] {
        let start = reference_position(root.split_ascii_whitespace())
            .map_err(io::Error::other)?
            .chess;
        assert!(reference_line_end(root, variation)?.is_checkmate());
        for depth in depths {
            replay_line(root, usize::from(depth), correct, variation)?;
            assert!(
                replay_line(root, usize::from(depth), wrong, variation).is_err(),
                "depth {depth}: accepted {wrong} for {correct}"
            );

            // UCI mate signs also encode distance parity. Flip the sign after
            // parsing to exercise the replay check at the correct distance.
            let score = reported_score(correct, depth)?;
            let result = principal_variation::verify(&start, depth, -score, variation);
            assert!(
                result
                    .as_ref()
                    .is_err_and(|error| error
                        .contains("principal variation does not end in the reported mate")),
                "depth {depth}: expected wrong mate sign to be rejected, got {result:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn rejects_mate_without_checkmate() -> io::Result<()> {
    let nonmate = ["a1a7"];
    let end = reference_line_end(WHITE_MATE_ROOT, &nonmate)?;
    assert!(!end.legal_moves().is_empty());
    assert!(reference_line_end(WHITE_MATE_ROOT, &WHITE_MATE_LINE)?.is_checkmate());
    let escape_root = "fen 6k1/6pp/8/8/8/8/8/R5K1 w - - 0 1";
    let checked = reference_line_end(escape_root, &WHITE_MATE_LINE)?;
    assert!(checked.is_check());
    assert!(reference_move(&checked, "g8f7").is_some());
    for depth in 2..=4 {
        replay_line(WHITE_MATE_ROOT, depth, "mate 1", &WHITE_MATE_LINE)?;
        assert_replay_rejection(
            replay_line(WHITE_MATE_ROOT, depth, "mate 1", &nonmate),
            depth,
            "principal variation does not end in the reported mate",
        );
        assert_replay_rejection(
            replay_line(escape_root, depth, "mate 1", &WHITE_MATE_LINE),
            depth,
            "principal variation does not end in the reported mate",
        );
    }
    Ok(())
}

#[test]
fn rejects_nonzero_stalemate_score() -> io::Result<()> {
    let root = "fen 7k/5K2/8/6Q1/8/8/8/8 w - - 0 1";
    // After Qg6, Black's king is outside check. White's king covers g8,
    // and the queen covers g7 and h7.
    let variation = ["g5g6"];
    assert!(reference_line_end(root, &variation)?.is_stalemate());
    for depth in 2..=4 {
        replay_line(root, depth, "cp 0", &variation)?;
        assert_replay_rejection(
            replay_line(root, depth, "cp 100", &variation),
            depth,
            &format!("principal variation expected {depth} plies, got 1"),
        );
    }
    Ok(())
}

// verification/expectations/syzygy/search/: roots outside the tables whose root moves
// enter positions the 3 and 4 piece tables hold (fisher-wkh.4). The replay
// reads the committed tables through shakmaty-syzygy and requires the score
// D128 gives the position where a variation ends.
const WON_CAPTURE: &str = "8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1";
const LOST_CAPTURE: &str = "8/8/P1R5/2k4P/7K/8/8/8 b - - 0 1";

fn syzygy_directory(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../verification/fixtures/syzygy")
        .join(name)
}

fn chess_from_fen(fen: &str) -> io::Result<Chess> {
    Ok(
        reference_position(format!("fen {fen}").split_ascii_whitespace())
            .map_err(io::Error::other)?
            .chess,
    )
}

/// At the horizon d4e5 ends at 373 for Black, where the material count gave 400 (pesto.py).
#[test]
fn with_tables_a_variation_may_end_at_a_table_position_with_its_score_under_the_tables()
-> io::Result<()> {
    variation_ends_at_a_table_position(373)
}

fn variation_ends_at_a_table_position(at_the_horizon: i32) -> io::Result<()> {
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let empty = principal_variation::Tables::open([syzygy_directory("empty").as_path()])?;
    for (fen, movement, score) in [
        (WON_CAPTURE, "d4e5", 19_999),
        (LOST_CAPTURE, "c5c6", -19_999),
    ] {
        let start = chess_from_fen(fen)?;
        for depth in 2..=4 {
            principal_variation::verify_with_tables(
                &committed,
                &[],
                &start,
                depth,
                score,
                [movement],
            )
            .map_err(io::Error::other)?;
            // The other sign, other table results and cp 400, the old
            // material count for the won capture.
            for wrong in [-score, 0, 1, -1, 400] {
                assert_eq!(
                    principal_variation::verify_with_tables(
                        &committed,
                        &[],
                        &start,
                        depth,
                        wrong,
                        [movement]
                    ),
                    Err(format!(
                        "{fen}: principal variation ends at a table position after 1 plies, \
                         so the score is {score}, not {wrong}"
                    )),
                    "{fen} at depth {depth}"
                );
            }
            // With no table loaded, the variation is short.
            for short in [
                principal_variation::verify_after(&[], &start, depth, score, [movement]),
                principal_variation::verify_with_tables(
                    &empty,
                    &[],
                    &start,
                    depth,
                    score,
                    [movement],
                ),
            ] {
                assert_eq!(
                    short,
                    Err(format!(
                        "{fen}: principal variation expected {depth} plies, got 1"
                    )),
                    "{fen} at depth {depth}"
                );
            }
        }
    }
    // At the horizon the evaluation supplies the score because there is no probe.
    principal_variation::verify_with_tables(
        &committed,
        &[],
        &chess_from_fen(WON_CAPTURE)?,
        1,
        at_the_horizon,
        ["d4e5"],
    )
    .map_err(io::Error::other)?;
    Ok(())
}

// Fisher-wkh.4's review: b6b7 checkmates and leaves 4 pieces after a
// capture. The table says the mated side loses, but only mate 1 scores it.
#[test]
fn with_tables_a_variation_that_ends_in_checkmate_has_a_mate_score() -> io::Result<()> {
    const ROOT: &str = "k7/1p6/1QK5/8/8/8/8/4N3 w - - 0 1";
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let start = chess_from_fen(ROOT)?;
    let mate_in_one = principal_variation::MATE_SCORE - 1;
    principal_variation::verify_with_tables(&committed, &[], &start, 2, mate_in_one, ["b6b7"])
        .map_err(io::Error::other)?;
    for score in [19_999, -19_999, 0, 1, -1] {
        assert_eq!(
            principal_variation::verify_with_tables(&committed, &[], &start, 2, score, ["b6b7"]),
            Err(format!(
                "{ROOT}: principal variation expected 2 plies, got 1"
            ))
        );
    }
    Ok(())
}

#[test]
fn with_tables_a_quiet_move_or_a_castling_right_is_no_table_position() -> io::Result<()> {
    // Rxh2 resets the clock and loses the castling right; Kf2 does not reset
    // the clock; and after bxa2 White keeps the castling right.
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    for (root, variation, depth, ok) in [
        ("4k3/8/8/8/8/8/7p/4K2R w K - 0 1", "h1h2", 2, true),
        ("4k3/8/8/8/8/8/7p/4K2R w K - 0 1", "e1f2", 2, false),
        ("4k3/8/8/8/8/1p6/P7/4K2R b K - 0 1", "b3a2", 2, false),
    ] {
        let start = chess_from_fen(root)?;
        let result = principal_variation::verify_with_tables(
            &committed,
            &[],
            &start,
            depth,
            19_999,
            [variation],
        );
        assert_eq!(result.is_ok(), ok, "{root} {variation}: {result:?}");
    }
    Ok(())
}

// D154 (fisher-wkh.6): at a root the tables rank, fisher reports each root
// move's table result, a win 20000 and a draw 0 whatever the ply, and no move
// beyond the searched depth. random-3:320 of
// verification/expectations/syzygy/search/root-ranks.tsv is a won root for Black, so for
// White to move the same board is lost; random-3:924 is a drawn root. The
// results come from shakmaty-syzygy, not from fisher. fisher-esh.10 replaces
// the D137 check that stood here, which read a ranked root's score as
// material.
const RANKED_WON: &str = "8/8/2p5/8/8/8/k7/4K3 b - - 0 1";
const RANKED_LOST: &str = "8/8/2p5/8/8/8/k7/4K3 w - - 0 1";
const RANKED_DRAWN: &str = "8/7k/8/4P3/8/8/8/2K5 w - - 0 1";

/// The replay with tables, for a search that looks past the horizon or not.
fn replay_with_tables(
    looks_past: bool,
    tables: &principal_variation::Tables,
    start: &Chess,
    depth: u8,
    score: i32,
    line: &[&str],
) -> Result<(), String> {
    if looks_past {
        principal_variation::verify_past_the_horizon_with_tables(
            tables,
            &[],
            start,
            depth,
            score,
            line,
        )
    } else {
        principal_variation::verify_with_tables(tables, &[], start, depth, score, line)
    }
}

#[test]
fn at_a_ranked_root_the_score_is_the_root_move_s_table_result() -> io::Result<()> {
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let wdl_only = principal_variation::Tables::wdl_only([syzygy_directory("").as_path()])?;
    let won = chess_from_fen(RANKED_WON)?;
    let lost = chess_from_fen(RANKED_LOST)?;
    let drawn = chess_from_fen(RANKED_DRAWN)?;
    for tables in [&committed, &wdl_only] {
        for looks_past in [false, true] {
            for (start, line, score) in [
                (&won, &["c6c5"][..], 20_000),
                (&won, &["c6c5", "e1d2"], 20_000),
                (&won, &["a2b1", "e1d2"], 20_000),
                (&lost, &["e1d2", "a2b1"], -20_000),
                (&drawn, &["e5e6", "h7g7"], 0),
                (&drawn, &["c1b2"], 0),
            ] {
                replay_with_tables(looks_past, tables, start, 2, score, line)
                    .map_err(io::Error::other)?;
            }
        }
    }
    // c6c5 is a winning pawn move: its root DTZ is 1, well inside the
    // fifty-move rule at a clock of 0, so it scores 20000 and nothing else,
    // with DTZ and without (Astra's review of #238: 1 was accepted).
    for tables in [&committed, &wdl_only] {
        assert_eq!(
            principal_variation::verify_with_tables(tables, &[], &won, 2, 1, ["c6c5"]),
            Err(format!(
                "{RANKED_WON}: at a root the tables rank, c6c5 scores 20000 (D154), not 1"
            ))
        );
    }
    Ok(())
}

/// D154 by DTZ on both sides of the fifty-move rule: a win or loss scores
/// 20000 or -20000 while the root move's DTZ and the root's halfmove clock
/// together stay within 100, and 1 or -1 past it. The root DTZs, from
/// python-chess's Syzygy reader as Stockfish 19's `root_probe` takes them:
/// a2b1 9 at `RANKED_WON`, so 91 and 92 lie either side; e1d2 -4 at
/// `RANKED_LOST`, so 96 and 97.
#[test]
fn at_a_ranked_root_the_clock_decides_between_a_table_win_and_a_cursed_one() -> io::Result<()> {
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    for (fen, movement, score, wrong) in [
        ("8/8/2p5/8/8/8/k7/4K3 b - - 91 1", "a2b1", 20_000, 1),
        ("8/8/2p5/8/8/8/k7/4K3 b - - 92 1", "a2b1", 1, 20_000),
        ("8/8/2p5/8/8/8/k7/4K3 w - - 96 1", "e1d2", -20_000, -1),
        ("8/8/2p5/8/8/8/k7/4K3 w - - 97 1", "e1d2", -1, -20_000),
    ] {
        let start = chess_from_fen(fen)?;
        for looks_past in [false, true] {
            replay_with_tables(looks_past, &committed, &start, 1, score, &[movement])
                .map_err(io::Error::other)?;
            assert_eq!(
                replay_with_tables(looks_past, &committed, &start, 1, wrong, &[movement]),
                Err(format!(
                    "{fen}: at a root the tables rank, {movement} scores {score} (D154), \
                     not {wrong}"
                ))
            );
        }
    }
    Ok(())
}

/// A draw by rule ends the line at a ranked root too (Astra's review of
/// #238): with the clock at 99, a2b1 reaches the hundredth ply, a draw, so
/// the line stops there and scores 0.
#[test]
fn at_a_ranked_root_a_draw_by_rule_ends_the_line() -> io::Result<()> {
    const AT_99: &str = "8/8/2p5/8/8/8/k7/4K3 b - - 99 1";
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let start = chess_from_fen(AT_99)?;
    for looks_past in [false, true] {
        replay_with_tables(looks_past, &committed, &start, 2, 0, &["a2b1"])
            .map_err(io::Error::other)?;
        assert_eq!(
            replay_with_tables(looks_past, &committed, &start, 2, 0, &["a2b1", "e1d2"]),
            Err(format!(
                "{AT_99}: principal variation continues after a draw by rule after 1 plies"
            ))
        );
    }
    Ok(())
}

#[test]
fn at_a_ranked_root_a_wrong_score_an_illegal_move_or_a_move_past_the_depth_fails() -> io::Result<()>
{
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let won = chess_from_fen(RANKED_WON)?;
    let drawn = chess_from_fen(RANKED_DRAWN)?;
    for looks_past in [false, true] {
        let replay = |start, depth, score, line: &[&str]| {
            replay_with_tables(looks_past, &committed, start, depth, score, line)
        };
        // D154 gives 20000 here. The wrong scores include the earlier
        // material count and the table win counted from the ply.
        for wrong in [100, 19_999, -20_000, 0] {
            assert_eq!(
                replay(&won, 2, wrong, &["c6c5", "e1d2"]),
                Err(format!(
                    "{RANKED_WON}: at a root the tables rank, c6c5 scores 20000 (D154), \
                     not {wrong}"
                ))
            );
        }
        assert_eq!(
            replay(&drawn, 2, 100, &["e5e6", "h7g7"]),
            Err(format!(
                "{RANKED_DRAWN}: at a root the tables rank, e5e6 scores 0 (D154), not 100"
            ))
        );
        // After c6c5 White is to move.
        assert_eq!(
            replay(&won, 2, 20_000, &["c6c5", "c5c4"]),
            Err(format!(
                "{RANKED_WON}: illegal principal variation move c5c4 after 1 plies"
            ))
        );
        // The ranked root limits the line to the searched depth,
        // including when the extra move is quiet.
        for (depth, line) in [
            (1, &["c6c5", "e1d2"][..]),
            (2, &["c6c5", "e1d2", "c5c4"]),
            (2, &["a2b1", "e1d2", "c6c5"]),
        ] {
            assert_eq!(
                replay(&won, depth, 20_000, line),
                Err(format!(
                    "{RANKED_WON}: principal variation exceeds depth {depth} at a root \
                     the tables rank"
                ))
            );
        }
    }
    Ok(())
}

/// The checkmate at the fifty-move limit of `search`'s Syzygy tests: g6g7
/// mates, and every other root move reaches the hundredth ply, a draw by
/// rule, at a root the tables rank. A line that ends in checkmate needs the
/// mate score, whatever the score reported (Astra's review of #238: cp
/// 20000 was accepted for g6g7).
#[test]
fn at_a_ranked_root_a_mate_is_reached_at_its_distance() -> io::Result<()> {
    const ROOT: &str = "7k/8/5KQ1/8/8/8/8/8 w - - 99 1";
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let start = chess_from_fen(ROOT)?;
    let mate_in_one = principal_variation::MATE_SCORE - 1;
    principal_variation::verify_with_tables(&committed, &[], &start, 1, mate_in_one, ["g6g7"])
        .map_err(io::Error::other)?;
    principal_variation::verify_with_tables(&committed, &[], &start, 1, 0, ["f6e6"])
        .map_err(io::Error::other)?;
    assert_eq!(
        principal_variation::verify_with_tables(&committed, &[], &start, 1, mate_in_one, ["f6e6"]),
        Err(format!(
            "{ROOT}: principal variation does not end in the reported mate"
        ))
    );
    assert_eq!(
        principal_variation::verify_with_tables(&committed, &[], &start, 1, 20_000, ["f6e6"]),
        Err(format!(
            "{ROOT}: at a root the tables rank, f6e6 scores 0 (D154), not 20000"
        ))
    );
    for looks_past in [false, true] {
        for wrong in [20_000, 0, -mate_in_one] {
            assert_eq!(
                replay_with_tables(looks_past, &committed, &start, 1, wrong, &["g6g7"]),
                Err(format!(
                    "{ROOT}: principal variation ends in checkmate after 1 plies, \
                     so the score is {mate_in_one}, not {wrong}"
                ))
            );
        }
    }
    Ok(())
}

/// A checkmate on the horizon at a ranked root (the re-check of pull request
/// #238): from `MATED_ON_THE_HORIZON` at depth 2, h1g1 e2d1 mates at ply 2.
/// A search that stops at the horizon uses the evaluation there, so
/// the root reports h1g1's table score, as main sends it (`cp -20000 pv h1g1
/// e2d1`); past the horizon the mate is seen (D141, D143) and only mate -1
/// stands.
const MATED_ON_THE_HORIZON: &str = "8/8/8/8/8/6K1/4Q3/7k b - - 0 1";

#[test]
fn at_a_ranked_root_a_mate_on_the_horizon_is_seen_only_past_it() -> io::Result<()> {
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let start = chess_from_fen(MATED_ON_THE_HORIZON)?;
    let line = ["h1g1", "e2d1"];
    let mated = -(principal_variation::MATE_SCORE - 2);
    assert_eq!(
        replay_with_tables(false, &committed, &start, 2, -20_000, &line),
        Ok(())
    );
    assert_eq!(
        replay_with_tables(false, &committed, &start, 2, mated, &line),
        Err(format!(
            "{MATED_ON_THE_HORIZON}: principal variation does not end in the reported mate"
        ))
    );
    assert_eq!(
        replay_with_tables(true, &committed, &start, 2, mated, &line),
        Ok(())
    );
    assert_eq!(
        replay_with_tables(true, &committed, &start, 2, -20_000, &line),
        Err(format!(
            "{MATED_ON_THE_HORIZON}: principal variation ends in checkmate after 2 plies, \
             so the score is {mated}, not -20000"
        ))
    );
    // Through the runner, as main sends it and as fisher-esh.5 will.
    with_horizon(false, || {
        replay_line_with_tables(MATED_ON_THE_HORIZON, 2, "cp -20000", &line)
    })?;
    with_horizon(true, || {
        replay_line_with_tables(MATED_ON_THE_HORIZON, 2, "mate -1", &line)
    })?;
    let error = rejection(with_horizon(true, || {
        replay_line_with_tables(MATED_ON_THE_HORIZON, 2, "cp -20000", &line)
    }));
    assert!(
        error.contains("so the score is -99998, not -20000"),
        "{error}"
    );
    Ok(())
}

/// The score's kind survives parsing (the re-check of pull request #238): a
/// `cp` in the range the replay reads as a mate is refused, so `cp 99999`
/// no longer passes for `mate 1` at the ranked mate in one, and `cp
/// -2147483648`, the least i32, is refused before any arithmetic.
#[test]
fn the_runner_refuses_a_centipawn_score_in_the_range_of_mates() -> io::Result<()> {
    const MATE_IN_ONE: &str = "7k/8/5KQ1/8/8/8/8/8 w - - 99 1";
    for looks_past in [false, true] {
        with_horizon(looks_past, || {
            replay_line_with_tables(MATE_IN_ONE, 1, "mate 1", &["g6g7"])
        })?;
        for (score, position, depth, line) in [
            ("cp 99999", MATE_IN_ONE, 1, &["g6g7"][..]),
            ("cp -99999", MATE_IN_ONE, 1, &["g6g7"]),
            (
                "cp -2147483648",
                WON_CAPTURE_MATE,
                4,
                &["h5h7", "a7b8", "c4b5", "b8c8"],
            ),
        ] {
            let error = rejection(with_horizon(looks_past, || {
                replay_line_with_tables(position, depth, score, line)
            }));
            assert!(
                error.contains("lies in the range of mate scores; a mate is sent as mate N"),
                "{score}: {error}"
            );
        }
    }
    Ok(())
}

/// The replay's arithmetic on a reported score is total (the re-check of
/// pull request #238: an odd-ply bound negated `i32::MIN` and panicked). The
/// extremes of `i32` give a replay error, in every form.
#[test]
fn the_replay_refuses_the_extremes_of_i32_without_panicking() -> io::Result<()> {
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let mate = chess_from_fen(WON_CAPTURE_MATE)?;
    let line = ["h5h7", "a7b8", "c4b5", "b8c8"];
    for score in [i32::MIN, i32::MAX, i32::MIN + 1] {
        for looks_past in [false, true] {
            assert!(
                replay_with_tables(looks_past, &committed, &mate, 4, score, &line).is_err(),
                "{score}"
            );
        }
        assert!(principal_variation::verify_after(&[], &mate, 4, score, line).is_err());
        assert!(
            principal_variation::verify_past_the_horizon_after(&[], &mate, 4, score, line).is_err()
        );
    }
    Ok(())
}

/// A searched record without a principal variation has its score checked
/// too (the third review of pull request #238): from the starting position,
/// `info depth 4 score cp -2147483648 nodes 20` passed in both modes.
#[test]
fn a_record_without_a_variation_has_its_score_checked() -> io::Result<()> {
    let transcript = "> position startpos\n> go depth 4\n\
                      < info depth 4 score {score} nodes {nodes}\n< bestmove {legal}\n! exit\n";
    for looks_past in [false, true] {
        for score in ["cp -2147483648", "cp 99999"] {
            let info = format!("info depth 4 score {score} nodes 20");
            let error = rejection(with_horizon(looks_past, || {
                run_against_fake(transcript, vec![vec![], vec![&info, "bestmove e2e4"]])
            }));
            assert!(
                error.contains("lies in the range of mate scores; a mate is sent as mate N"),
                "{score}: {error}"
            );
        }
        with_horizon(looks_past, || {
            run_against_fake(
                transcript,
                vec![
                    vec![],
                    vec!["info depth 4 score cp 0 nodes 20", "bestmove e2e4"],
                ],
            )
        })?;
    }
    Ok(())
}

/// A line of 256 legal plies from the starting position, its last a
/// capture (the third review of pull request #238): past the horizon at
/// depth 255 its last move is played from the depth, so the replay counts a
/// 256th ply, which a `u8` does not hold.
const LONG_LINE: [&str; 16] = [
    "b1c3 b8c6 c3d5 c6e5 d5b6 e5c4 g1f3 c4a3 f3h4 a3b5 h4f5 b5d6 h1g1 a8b8 b6a4 g8h6",
    "a1b1 e7e6 a4c5 h8g8 f5d4 d8e7 c5a4 e7f6 d4b5 f6f3 g1h1 f3a3 a4c5 a3b3 b1a1 d6c4",
    "h1g1 b3b4 g1h1 b4c3 c5a4 h6f5 b5d4 g8h8 g2g4 c4a5 a4b6 e8e7 b6a4 c3d3 a4c5 d3c4",
    "c5e4 c4a6 f1h3 b8a8 a1b1 a6d3 e4c3 e7d6 d4b5 d6e5 c3e4 f5h6 e4c5 f8e7 c5a4 c7c6",
    "b5d4 e7f8 a4c5 h6g8 h1g1 d3e3 c5e4 e3c3 d4f5 e5f4 e4g5 f8d6 f5e7 a8b8 g5e4 c3c4",
    "e1f1 c4d4 g1h1 d4d5 f1g2 d6c5 d2d3 f4e5 g2g3 c5d6 b1a1 a5b3 c1g5 d5b5 e7d5 b3c1",
    "h3f1 d6b4 d1e1 b4a5 g3h4 b5b6 d5f4 b6b4 f4g2 b4b6 g5f4 e5d5 e4c5 d5c5 f4d6 c5d4",
    "g2f4 a5c3 h4g5 b6c5 f4d5 c5b6 d6b4 b8a8 e1d1 g8e7 d1d2 c1b3 d2f4 d4d5 f4c1 d5e5",
    "b4a3 b3c5 g5h4 c5a4 b2b4 c3b2 c1g5 e5d4 a1c1 a4c3 g5f4 d4d5 f4d6 d5d6 c1b1 b2c1",
    "h4h5 c1d2 a3b2 d2h6 f1h3 h6f4 b2a3 f4d2 b1d1 h8e8 d1f1 c3e2 h3g2 e8f8 g2d5 f8d8",
    "f1d1 d8e8 h1e1 e8d8 d5b3 b6e3 e1f1 e3g3 a3b2 g3h4 h5h4 e2g3 f1g1 e7f5 h4h3 d8f8",
    "d1c1 a8b8 c2c4 d2g5 g1e1 f5h4 b2c3 g5h6 c3e5 d6e7 e1f1 g3e4 e5d6 e7d8 c1e1 f8h8",
    "f1h1 h4g2 b3a4 e4c3 d6g3 g2e3 h3h4 h8e8 a4d1 a7a6 d1a4 e3c2 h1g1 e8f8 g3d6 c3e4",
    "e1f1 b8a8 d6e5 e4d6 f1b1 h6d2 b1c1 d2f4 g1g2 d8e8 e5c3 c2e1 c1d1 f4e3 c3e5 e1c2",
    "g4g5 e8e7 e5a1 a8b8 h4g3 c2a3 a1b2 d6b5 g3h3 f8g8 g2g3 e7f8 h3h4 e3c1 b2a1 c1b2",
    "g3g2 b2f6 g2g3 b5d6 d1b1 f6e7 a1c3 c6c5 c3a1 g8h8 a1c3 d6e8 b1h1 b8a8 h1g1 e7g5",
];

#[test]
fn a_variation_beyond_255_plies_is_refused_without_panicking() {
    let line: Vec<&str> = LONG_LINE
        .iter()
        .flat_map(|moves| moves.split(' '))
        .collect();
    assert_eq!(line.len(), 256);
    let start = Chess::default();
    assert_eq!(
        principal_variation::verify_past_the_horizon_after(&[], &start, 255, 0, &line),
        Err(format!(
            "{}: principal variation runs past 255 plies",
            Fen::from_position(&start, EnPassantMode::Always)
        ))
    );
}

// The replays keep the variations used in fisher-esh.10 for the Syzygy
// positions in verification/expectations/syzygy/sessions/search/. Their evaluations come from
// verification/expectations/piece-square-tables/runner-fixtures.md. At depth 3 the
// lost-capture replay ends in c6b5 (cp -1026). The reference in
// verification/expectations/past-the-horizon/syzygy/root-scores.tsv ends in c6c5 (cp -1010).
const WON_CAPTURE_MATE: &str = "8/k6p/5R2/7R/2K5/8/8/8 w - - 0 1";
const LOST_CAPTURE_LINE: [&str; 5] = ["c5b5", "a6a7", "b5c6", "a7a8q", "c6b5"];

/// The three lines end at -1026, 1062 and 117 for the root's side (pesto.py).
#[test]
fn past_the_horizon_with_tables_a_line_may_run_past_the_depth_under_the_tables() -> io::Result<()> {
    line_may_run_past_the_depth([-1026, 1062, 117])
}

fn line_may_run_past_the_depth([lost_line, mate_line, won_line]: [i32; 3]) -> io::Result<()> {
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let lost = chess_from_fen(LOST_CAPTURE)?;
    let mate = chess_from_fen(WON_CAPTURE_MATE)?;
    let won = chess_from_fen(WON_CAPTURE)?;
    // lost-capture at depth 3: b5c6 takes the rook on the horizon, a7a8q
    // promotes past it and c6b5 answers the check.
    principal_variation::verify_past_the_horizon_with_tables(
        &committed,
        &[],
        &lost,
        3,
        lost_line,
        LOST_CAPTURE_LINE,
    )
    .map_err(io::Error::other)?;
    // won-capture-mate at depth 1: h5h7 takes with check, a7b8 answers it.
    principal_variation::verify_past_the_horizon_with_tables(
        &committed,
        &[],
        &mate,
        1,
        mate_line,
        ["h5h7", "a7b8"],
    )
    .map_err(io::Error::other)?;
    // won-capture at depth 1: after d4e5 White's king takes the knight past
    // the horizon, where nothing is probed (D142). The evaluation gives cp 117.
    principal_variation::verify_past_the_horizon_with_tables(
        &committed,
        &[],
        &won,
        1,
        won_line,
        ["d4e5", "g3f2"],
    )
    .map_err(io::Error::other)?;
    // Inside the depth a table position still ends the line with its score.
    principal_variation::verify_past_the_horizon_with_tables(
        &committed,
        &[],
        &won,
        2,
        19_999,
        ["d4e5"],
    )
    .map_err(io::Error::other)?;
    // The replay that stops at the horizon refuses both lines.
    assert_eq!(
        principal_variation::verify_with_tables(
            &committed,
            &[],
            &lost,
            3,
            lost_line,
            LOST_CAPTURE_LINE
        ),
        Err(format!(
            "{LOST_CAPTURE}: principal variation exceeds depth 3"
        ))
    );
    assert_eq!(
        principal_variation::verify_with_tables(
            &committed,
            &[],
            &mate,
            1,
            mate_line,
            ["h5h7", "a7b8"]
        ),
        Err(format!(
            "{WON_CAPTURE_MATE}: principal variation exceeds depth 1"
        ))
    );
    Ok(())
}

/// The lines end at -1026 and 1062, and d4e5 at the horizon at 373 (pesto.py).
#[test]
fn past_the_horizon_with_tables_a_wrong_line_fails_under_the_tables() -> io::Result<()> {
    wrong_line_fails(([-1026, 1062, 373], "evaluation"))
}

fn wrong_line_fails(
    ([lost_line, mate_line, won_at_the_horizon], name): ([i32; 3], &str),
) -> io::Result<()> {
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let lost = chess_from_fen(LOST_CAPTURE)?;
    let mate = chess_from_fen(WON_CAPTURE_MATE)?;
    let won = chess_from_fen(WON_CAPTURE)?;
    let replay = |start, depth, score, line: &[&str]| {
        principal_variation::verify_past_the_horizon_with_tables(
            &committed,
            &[],
            start,
            depth,
            score,
            line,
        )
    };
    // After a7b8 Black is to move no more.
    assert_eq!(
        replay(&mate, 1, mate_line, &["h5h7", "a7b8", "b8c8"]),
        Err(format!(
            "{WON_CAPTURE_MATE}: illegal principal variation move b8c8 after 2 plies"
        ))
    );
    // A line that does not reach its score.
    assert_eq!(
        replay(&mate, 1, 900, &["h5h7", "a7b8"]),
        Err(format!(
            "{WON_CAPTURE_MATE}: principal variation ends with {name} {mate_line}, not the score 900"
        ))
    );
    assert_eq!(
        replay(&lost, 3, -700, &LOST_CAPTURE_LINE),
        Err(format!(
            "{LOST_CAPTURE}: principal variation ends with {name} {lost_line}, not the score -700"
        ))
    );
    // A quiet move past the horizon, out of check.
    assert_eq!(
        replay(&lost, 3, lost_line, &["c5b5", "a6a7", "b5c6", "h4g4"]),
        Err(format!(
            "{LOST_CAPTURE}: principal variation plays h4g4 after 3 plies, past the horizon, \
             which is neither a capture nor a promotion to a queen, out of check"
        ))
    );
    // A line that stops where its side is in check, which may not stand pat.
    assert_eq!(
        replay(&mate, 1, mate_line, &["h5h7"]),
        Err(format!(
            "{WON_CAPTURE_MATE}: principal variation ends in check after 1 plies, \
             where the side to move may not stand pat"
        ))
    );
    // Nothing is probed on the horizon (D142): d4e5 at depth 1 is not the
    // table's win.
    assert_eq!(
        replay(&won, 1, 19_999, &["d4e5"]),
        Err(format!(
            "{WON_CAPTURE}: principal variation ends with {name} {won_at_the_horizon}, not the score 19999"
        ))
    );
    Ok(())
}

/// D128 inside the depth, before each further move (Astra's review of
/// #238, which found only the last position probed). `DRAWN_CAPTURE` is the
/// root of `drawn-capture.uci`: after d3e5 the knights stand against the
/// king, a draw the tables give exactly, with a ply of depth left, so the
/// search returns 0 there and plays nothing below it. After h5h7 at
/// `WON_CAPTURE_MATE` the two rooks win: a bound, which lets the line play on
/// only to a score that respects it, as the mate at ply 3 does.
const DRAWN_CAPTURE: &str = "8/8/7k/n3P3/8/3n4/4K3/8 b - - 0 1";

#[test]
fn inside_the_depth_a_table_position_ends_or_bounds_the_line() -> io::Result<()> {
    let committed = principal_variation::Tables::open([syzygy_directory("").as_path()])?;
    let drawn = chess_from_fen(DRAWN_CAPTURE)?;
    let mate = chess_from_fen(WON_CAPTURE_MATE)?;
    for looks_past in [false, true] {
        let replay = |start, depth, score, line: &[&str]| {
            replay_with_tables(looks_past, &committed, start, depth, score, line)
        };
        assert_eq!(replay(&drawn, 2, 0, &["d3e5"]), Ok(()));
        assert_eq!(
            replay(&drawn, 2, 600, &["d3e5", "e2f1"]),
            Err(format!(
                "{DRAWN_CAPTURE}: principal variation continues after a table position with \
                 an exact result after 1 plies"
            ))
        );
        // The win of h5h7 is a lower bound for White: a line may end there
        // at 19999 or continue to the mate. A score below the bound fails.
        // At depth 4, where both searches see the mate at ply 3.
        assert_eq!(replay(&mate, 4, 19_999, &["h5h7"]), Ok(()));
        assert_eq!(
            replay(
                &mate,
                4,
                principal_variation::MATE_SCORE - 3,
                &["h5h7", "a7b8", "f6f8"]
            ),
            Ok(())
        );
        assert_eq!(
            replay(&mate, 4, 1000, &["h5h7", "a7b8", "c4b5", "b8c8"]),
            Err(format!(
                "{WON_CAPTURE_MATE}: principal variation plays on past a table bound of -19999 \
                 after 1 plies, but its score 1000 does not respect it"
            ))
        );
    }
    Ok(())
}

/// The runner itself, with a `SyzygyPath` and the two lines of the
/// successors: it replays them past the horizon only when it expects that
/// search, and refuses them otherwise (fisher-esh.10).
fn replay_line_with_tables(
    position: &str,
    depth: u8,
    score: &str,
    variation: &[&str],
) -> io::Result<Vec<String>> {
    const SET: &str = "setoption name SyzygyPath value verification/fixtures/syzygy";
    const FOUND: &str = "info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man).";
    let info = format!(
        "info depth {depth} multipv 1 score {score} nodes 1 nps 1000 tbhits 1 time 1 pv {}",
        variation.join(" ")
    );
    let bestmove = match variation {
        [first, second, ..] => format!("bestmove {first} ponder {second}"),
        [first] => format!("bestmove {first}"),
        [] => return Err(io::Error::other("missing first move of the variation")),
    };
    let transcript = format!(
        "> {SET}\n< {FOUND}\n> position fen {position}\n> go depth {depth}\n< {info}\n\
         < {bestmove}\n! exit\n"
    );
    run_against_fake(
        &transcript,
        vec![vec![FOUND], vec![], vec![&info, &bestmove]],
    )
}

#[test]
fn the_runner_ranks_only_eligible_root_moves_with_partial_tables() -> io::Result<()> {
    // Astra's PR #327 replay witness. Qxd8+ wins in KQvKB. A quiet queen move
    // can leave KQvKRB, for which these directories have no table.
    let separator = if cfg!(windows) { ';' } else { ':' };
    let found = "info string Found 36 WDL and 36 DTZ tablebase files (up to 5-man).";
    let info = "info depth 1 multipv 1 score cp 20000 nodes 1 nps 1000 tbhits 1 time 1 pv a5d8";
    let bestmove = "bestmove a5d8";
    let transcript = format!(
        "> setoption name SyzygyPath value verification/fixtures/syzygy{separator}verification/fixtures/syzygy/five pieces\n\
         < {found}\n> position fen 1b1r3k/8/8/Q7/8/8/6K1/8 w - - 0 1\n\
         > go depth 1 searchmoves a5d8\n< {info}\n< {bestmove}\n! exit\n"
    );
    with_horizon(true, || {
        run_against_fake(&transcript, vec![vec![found], vec![], vec![info, bestmove]])
    })?;
    Ok(())
}

/// The two lines end at -1026 and 1062 (pesto.py).
#[test]
fn the_runner_replays_a_syzygy_session_past_the_horizon_when_it_expects_that_search_under_the_tables()
-> io::Result<()> {
    syzygy_session_past_the_horizon(["cp -1026", "cp 1062"])
}

fn syzygy_session_past_the_horizon([lost_line, mate_line]: [&str; 2]) -> io::Result<()> {
    for (position, depth, score, line) in [
        (LOST_CAPTURE, 3, lost_line, &LOST_CAPTURE_LINE[..]),
        (WON_CAPTURE_MATE, 1, mate_line, &["h5h7", "a7b8"]),
    ] {
        with_horizon(true, || {
            replay_line_with_tables(position, depth, score, line)
        })?;
        let error = rejection(with_horizon(false, || {
            replay_line_with_tables(position, depth, score, line)
        }));
        assert!(
            error.contains(&format!("principal variation exceeds depth {depth}")),
            "{position}: {error}"
        );
    }
    // At a ranked root a move past the depth fails either way.
    for looks_past in [false, true] {
        with_horizon(looks_past, || {
            replay_line_with_tables(RANKED_WON, 2, "cp 20000", &["c6c5", "e1d2"])
        })?;
        let error = rejection(with_horizon(looks_past, || {
            replay_line_with_tables(RANKED_WON, 1, "cp 20000", &["c6c5", "e1d2"])
        }));
        assert!(
            error.contains("principal variation exceeds depth 1 at a root the tables rank"),
            "{error}"
        );
    }
    Ok(())
}

// The root before 26...Qb1 of opening 4 (verification/expectations/draws/README.md), with
// the moves that reach it and from its FEN alone. With the moves, a2b1 makes
// the third occurrence of its position.
const OPENING_4_MOVES: &str = "fen 1nb1k1nr/1pp2pp1/4p2p/8/3p1P2/5N2/2qPPKPP/5BR1 b k - 1 22 \
                               moves c2b1 g1h1 b1a2 h1g1 a2b1 g1h1 b1a2 h1g1";
const OPENING_4_FEN: &str = "fen 1nb1k1nr/1pp2pp1/4p2p/8/3p1P2/5N2/q2PPKPP/5BR1 b k - 9 26";

#[test]
fn accepts_a_variation_that_ends_at_a_third_occurrence_with_score_0() -> io::Result<()> {
    for depth in 1..=4 {
        replay_line(OPENING_4_MOVES, depth, "cp 0", &["a2b1"])?;
        assert_replay_rejection(
            replay_line(OPENING_4_MOVES, depth, "cp 1400", &["a2b1"]),
            depth,
            "principal variation ends at a draw by rule after 1 plies, so the score is 0, not 1400",
        );
    }
    Ok(())
}

/// From the FEN alone, a2b1 ends at 1433 for Black (pesto.py).
#[test]
fn the_replay_sees_a_third_occurrence_only_with_the_moves_of_the_position_command_under_the_tables()
-> io::Result<()> {
    third_occurrence_only_with_the_moves(1433, "evaluation")
}

fn third_occurrence_only_with_the_moves(score: i32, name: &str) -> io::Result<()> {
    // From the FEN alone, a2b1 reaches no draw. The evaluation gives its
    // score, which the earlier material count gave as cp 1400.
    replay_line(OPENING_4_FEN, 1, &format!("cp {score}"), &["a2b1"])?;
    assert_replay_rejection(
        replay_line(OPENING_4_FEN, 1, "cp 0", &["a2b1"]),
        1,
        &format!("principal variation ends with {name} {score}, not the score 0"),
    );
    for depth in 2..=4 {
        assert_replay_rejection(
            replay_line(OPENING_4_FEN, depth, "cp 0", &["a2b1"]),
            depth,
            &format!("principal variation expected {depth} plies, got 1"),
        );
    }
    Ok(())
}

/// After c1c2 the evaluation is 1385 for White (pesto.py).
#[test]
fn accepts_a_variation_that_ends_at_a_halfmove_clock_of_100_with_score_0_under_the_tables()
-> io::Result<()> {
    ends_at_a_halfmove_clock_of_100(1385)
}

fn ends_at_a_halfmove_clock_of_100(capture: i32) -> io::Result<()> {
    let root = "fen 8/8/8/4k3/8/8/2r5/2R1K2Q w - - 99 80";
    // The capture resets the halfmove clock, so the evaluation gives the score.
    replay_line(root, 1, &format!("cp {capture}"), &["c1c2"])?;
    for depth in 1..=3 {
        replay_line(root, depth, "cp 0", &["c1b1"])?;
        assert_replay_rejection(
            replay_line(root, depth, "cp 900", &["c1b1"]),
            depth,
            "principal variation ends at a draw by rule after 1 plies, so the score is 0, not 900",
        );
    }
    Ok(())
}

#[test]
fn a_checkmate_at_a_halfmove_clock_of_100_stands() -> io::Result<()> {
    // From verification/expectations/draws/: the hundredth ply, Ra8, is checkmate.
    let root = "fen 6k1/8/6K1/8/8/8/8/R7 w - - 99 71";
    assert!(reference_line_end(root, &["a1a8"])?.is_checkmate());
    for depth in 2..=4 {
        replay_line(root, depth, "mate 1", &["a1a8"])?;
        assert_replay_rejection(
            replay_line(root, depth, "cp 0", &["a1a8"]),
            depth,
            &format!("principal variation expected {depth} plies, got 1"),
        );
    }
    Ok(())
}

#[test]
fn accepts_a_variation_that_ends_at_insufficient_material_with_score_0() -> io::Result<()> {
    // Bxc3 leaves a king and bishop against a king.
    let root = "fen 8/8/8/4k3/8/2p5/3B4/4K3 w - - 0 1";
    for depth in 1..=2 {
        replay_line(root, depth, "cp 0", &["d2c3"])?;
        assert_replay_rejection(
            replay_line(root, depth, "cp 300", &["d2c3"]),
            depth,
            "principal variation ends at a draw by rule after 1 plies, so the score is 0, not 300",
        );
    }
    Ok(())
}

#[test]
fn checks_the_staged_second_occurrence() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = include_str!("../../../verification/fixtures/second-occurrence-fortress.tsv");
    let mut rows = fixture
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .enumerate()
        .peekable();
    if rows.peek().is_none() {
        return Err("second-occurrence-fortress.tsv has no data rows".into());
    }
    let mut errors = Vec::new();
    for (line_index, line) in rows {
        let fields: Vec<_> = line.split('\t').collect();
        let [kind, name, fen, earlier, after, number, expected] = fields.as_slice() else {
            return Err(format!(
                "second-occurrence-fortress.tsv row {}: expected seven fields",
                line_index + 1
            )
            .into());
        };
        if let Err(error) =
            check_second_occurrence_line(kind, fen, earlier, after, number, expected)
        {
            errors.push(format!(
                "second-occurrence-fortress.tsv row {} ({name}): {error}",
                line_index + 1
            ));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    Ok(())
}

fn check_second_occurrence_line(
    kind: &str,
    fen: &str,
    earlier: &str,
    after: &str,
    number: &str,
    expected: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let earlier = earlier.split_ascii_whitespace().filter(|&text| text != "-");
    let root_command = format!("fen {fen} moves");
    let command = root_command.split_ascii_whitespace().chain(earlier.clone());
    let after = after.split_ascii_whitespace();
    match kind {
        "replay" => {
            let root = reference_position(command)?;
            let depth = number.parse()?;
            let score = expected.parse()?;
            principal_variation::verify_past_the_horizon_after(
                &root.earlier,
                &root.chess,
                depth,
                score,
                after.clone(),
            )?;
            principal_variation::verify_after(&root.earlier, &root.chess, depth, score, after)?;
        }
        "verdict" => {
            let index: usize = number.parse()?;
            let earlier_moves = earlier.count();
            if index != earlier_moves {
                return Err(format!(
                    "root index {index} differs from {earlier_moves} earlier moves"
                )
                .into());
            }
            let end = reference_position(command.chain(after))?;
            if end.earlier.len() == index {
                return Err("verdict requires moves after the root".into());
            }
            let mut game = end.earlier;
            game.push(end.chess);
            let actual = principal_variation::second_occurrence_after_root(&game, index);
            let verdict = match expected {
                "yes" => true,
                "no" => false,
                _ => return Err(format!("expected yes or no, got {expected:?}").into()),
            };
            if actual != verdict {
                return Err(format!("expected {expected}, got {actual}").into());
            }
        }
        _ => return Err(format!("unknown row kind {kind:?}").into()),
    }
    Ok(())
}

/// At `search`'s staged fortress, the replay ends the variations as draws at the second
/// occurrence after the root. Back at the root after four plies the tables score it cp -78 for
/// White, and after h1g2 a8b8 g2f1 b8a8 f1g2 cp -44
/// (`verification/expectations/piece-square-tables/pesto.py`).
#[test]
fn a_second_occurrence_after_the_root_ends_a_variation_with_score_0_under_the_tables()
-> io::Result<()> {
    second_occurrence_ends_a_variation(
        "k2b1b2/p1pPp1p1/P1P1P1P1/8/8/8/8/7K w - - 0 1",
        -78,
        "evaluation",
        -44,
    )
}

/// The checks of the test above at `fortress`: `at_the_root` is the
/// evaluation back at the root after four plies, `named` the word the replay
/// gives it, and `after_g2f1` the evaluation after g2f1 b8a8 f1g2 from the
/// position after h1g2 a8b8.
fn second_occurrence_ends_a_variation(
    fortress: &str,
    at_the_root: i32,
    named: &str,
    after_g2f1: i32,
) -> io::Result<()> {
    let start = chess_from_fen(fortress)?;
    let after_the_root = ["h1g2", "a8b8", "g2f1", "b8a8", "f1g2"];
    let at_the_root_line = ["h1g2", "a8b8", "g2h1", "b8a8"];
    for looks_past in [false, true] {
        let replay = |depth, score, line: &[&str]| {
            if looks_past {
                principal_variation::verify_past_the_horizon_after(&[], &start, depth, score, line)
            } else {
                principal_variation::verify_after(&[], &start, depth, score, line)
            }
        };
        assert_eq!(
            replay(5, -200, &after_the_root),
            Err(format!(
                "{fortress}: principal variation ends at a draw by rule after 5 plies, \
                 so the score is 0, not -200"
            ))
        );
        // The line ends at the second occurrence, in either replay (Astra's
        // review of #238: the replay that stops at the horizon played on).
        let played_on = ["h1g2", "a8b8", "g2f1", "b8a8", "f1g2", "a8b8"];
        assert_eq!(
            replay(6, 0, &played_on),
            Err(format!(
                "{fortress}: principal variation continues after a second occurrence after \
                 the root after 5 plies"
            ))
        );
        assert_eq!(replay(4, at_the_root, &at_the_root_line), Ok(()));
        assert_eq!(
            replay(4, 0, &at_the_root_line),
            Err(format!(
                "{fortress}: principal variation ends with {named} {at_the_root}, not the score 0"
            ))
        );
    }
    // Played by the position command, the root's earlier occurrence lies
    // before the root: the line that came back to it is still no draw.
    let root = reference_line_end(&format!("fen {fortress}"), &["h1g2", "a8b8"])?;
    let earlier = [
        start.clone(),
        reference_line_end(&format!("fen {fortress}"), &["h1g2"])?,
    ];
    assert_eq!(
        principal_variation::verify_after(&earlier, &root, 3, after_g2f1, ["g2f1", "b8a8", "f1g2"]),
        Ok(())
    );
    Ok(())
}

// The replay of D5 for a variation that runs past the horizon (fisher-esh.2,
// D141 to D143 and D151), on variations reasoned by hand from the staged
// exchanges of verification/expectations/past-the-horizon/. The same cases run on the copy
// in the tests of `search`.
mod past_the_horizon {
    use std::io;

    use super::{chess_from_fen, principal_variation};

    /// The queen takes a defended pawn.
    const QUEEN: &str = "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1";
    /// The capture that gives check.
    const CHECK: &str = "r5k1/8/8/3p2p1/7n/8/8/1K5Q w - - 0 1";
    /// The capture that stalemates.
    const STALEMATE: &str = "k7/8/1p6/1Q6/8/8/8/7K w - - 0 1";
    /// The rook mate in two: d3c4, a5a4 forced, f6a6.
    const ROOK_MATE: &str = "8/8/5R2/k7/8/3K4/8/8 w - - 0 1";

    fn replay(fen: &str, depth: u8, score: i32, line: &[&str]) -> io::Result<Result<(), String>> {
        Ok(principal_variation::verify_past_the_horizon_after(
            &[],
            &chess_from_fen(fen)?,
            depth,
            score,
            line,
        ))
    }

    /// After Qxd5 cxd5 the evaluation is -87 for White (pesto.py).
    #[test]
    fn a_capture_taken_back_past_the_depth_ends_where_the_evaluation_is_the_score() -> io::Result<()>
    {
        capture_taken_back(-87, "evaluation")
    }

    fn capture_taken_back(end: i32, name: &str) -> io::Result<()> {
        assert_eq!(replay(QUEEN, 1, end, &["d1d5", "c6d5"])?, Ok(()));
        assert_eq!(
            replay(QUEEN, 1, 800, &["d1d5", "c6d5"])?,
            Err(format!(
                "{QUEEN}: principal variation ends with {name} {end}, not the score 800"
            ))
        );
        assert_eq!(
            principal_variation::verify_after(
                &[],
                &chess_from_fen(QUEEN)?,
                1,
                end,
                ["d1d5", "c6d5"]
            ),
            Err(format!("{QUEEN}: principal variation exceeds depth 1"))
        );
        Ok(())
    }

    #[test]
    fn past_the_depth_a_quiet_move_out_of_check_is_rejected() -> io::Result<()> {
        assert_eq!(
            replay(QUEEN, 1, 700, &["d1d2", "h8g8"])?,
            Err(format!(
                "{QUEEN}: principal variation plays h8g8 after 1 plies, past the horizon, \
                 which is neither a capture nor a promotion to a queen, out of check"
            ))
        );
        Ok(())
    }

    /// After Qxd5+ Kh7 Qxa8 the evaluation is -555 for Black (pesto.py).
    #[test]
    fn past_the_depth_a_side_in_check_plays_any_move_and_may_not_stand_pat_under_the_tables()
    -> io::Result<()> {
        side_in_check_plays_any_move(555)
    }

    fn side_in_check_plays_any_move(end: i32) -> io::Result<()> {
        assert_eq!(replay(CHECK, 1, end, &["h1d5", "g8h7", "d5a8"])?, Ok(()));
        assert_eq!(
            replay(CHECK, 1, 0, &["h1d5"])?,
            Err(format!(
                "{CHECK}: principal variation ends in check after 1 plies, \
                 where the side to move may not stand pat"
            ))
        );
        Ok(())
    }

    #[test]
    fn past_the_depth_a_stalemate_scores_0() -> io::Result<()> {
        assert_eq!(replay(STALEMATE, 1, 0, &["b5b6"])?, Ok(()));
        assert_eq!(
            replay(STALEMATE, 1, 900, &["b5b6"])?,
            Err(format!(
                "{STALEMATE}: principal variation ends in stalemate after 1 plies, \
                 so the score is 0, not 900"
            ))
        );
        Ok(())
    }

    /// The line ends at -87 (pesto.py).
    #[test]
    fn the_runner_accepts_a_variation_past_the_depth_under_the_pv_allowance_under_the_tables()
    -> io::Result<()> {
        variation_past_the_depth_under_the_pv_allowance(-87)
    }

    fn variation_past_the_depth_under_the_pv_allowance(score: i32) -> io::Result<()> {
        let info =
            format!("info depth 1 multipv 1 score cp {score} nodes 2 nps 2000 time 1 pv d1d5 c6d5");
        let bestmove = "bestmove d1d5 ponder c6d5";
        let transcript = format!(
            "> position fen {QUEEN}\n> go depth 1\n\
             < info depth 1 multipv 1 score cp {score} nodes {{nodes}} nps {{nps}} time {{time}} pv {{pv}}\n\
             < {bestmove}\n! exit\n"
        );
        super::with_horizon(true, || {
            super::run_against_fake(&transcript, vec![vec![], vec![info.as_str(), bestmove]])
        })?;
        Ok(())
    }

    /// Black is mated a ply past the depth: Ka1, Qxa2. Both Python
    /// references give depth 1, `mate -1`, `pv b1a1 c2a2`.
    #[test]
    fn the_runner_accepts_a_mate_past_the_depth() -> io::Result<()> {
        super::with_horizon(true, || {
            super::replay_line(
                "fen 8/8/8/8/8/1K6/p1Q5/1k6 b - - 0 1",
                1,
                "mate -1",
                &["b1a1", "c2a2"],
            )
        })?;
        Ok(())
    }

    /// Above the depth the runner replays, a mate score must still fit
    /// fisher's count of plies and be reached by its variation: `e2e4`
    /// from the starting position reaches no checkmate (the review of pull
    /// request #223).
    #[test]
    fn the_runner_rejects_a_mate_its_variation_cannot_reach() {
        for (score, expected) in [
            (
                "mate 32767",
                "mate 32767 is 65533 plies, more than a mate distance holds",
            ),
            (
                "mate 3",
                "mate 3 is 5 plies, but the principal variation has 1 moves",
            ),
            (
                "mate -2",
                "mate -2 is 4 plies, but the principal variation has 1 moves",
            ),
        ] {
            let error = super::rejection(super::with_horizon(true, || {
                super::replay_line("startpos", 5, score, &["e2e4"])
            }));
            assert!(error.contains(expected), "{score}: {error}");
        }
    }

    /// The clock reaches 100 on Qd4: a draw by rule. Bxd4 would then leave
    /// insufficient material, which also scores 0.
    const FIFTY: &str = "7k/6b1/8/8/8/8/8/K2Q4 w - - 99 1";

    #[test]
    fn a_variation_stops_at_a_draw_by_rule() -> io::Result<()> {
        assert_eq!(replay(FIFTY, 1, 0, &["d1d4"])?, Ok(()));
        let start = chess_from_fen(FIFTY)?;
        assert_eq!(
            principal_variation::verify_after(&[], &start, 1, 0, ["d1d4"]),
            Ok(())
        );
        let expected = Err(format!(
            "{FIFTY}: principal variation continues after a draw by rule after 1 plies"
        ));
        assert_eq!(replay(FIFTY, 1, 0, &["d1d4", "g7d4"])?, expected);
        assert_eq!(
            principal_variation::verify_after(&[], &start, 2, 0, ["d1d4", "g7d4"]),
            expected
        );
        Ok(())
    }

    #[test]
    fn a_checkmate_at_the_horizon_is_a_mate_score() -> io::Result<()> {
        let mate = principal_variation::MATE_SCORE - 3;
        let line = ["d3c4", "a5a4", "f6a6"];
        assert_eq!(replay(ROOK_MATE, 3, mate, &line)?, Ok(()));
        assert_eq!(
            principal_variation::verify(&chess_from_fen(ROOK_MATE)?, 3, mate, line),
            Err(format!(
                "{ROOK_MATE}: principal variation does not end in the reported mate"
            ))
        );
        assert_eq!(
            replay(ROOK_MATE, 3, 500, &line)?,
            Err(format!(
                "{ROOK_MATE}: principal variation ends in checkmate after 3 plies, \
                 so the score is a mate, not 500"
            ))
        );
        Ok(())
    }
}

// The options of fisher-r6y D155 in the replay (fisher-a2q.10 to
// fisher-a2q.12, staged on 2026-12-03): the runner keeps the values a
// session sets and replays a variation under D159, so a session of
// verification/expectations/syzygy/options/ is judged by Stockfish 19's rules for them.
// The positions are that directory's; the table results are
// shakmaty-syzygy's, not fisher's.
const CURSED_CAPTURE: &str = "8/3B2R1/8/6n1/2r5/4K3/8/6k1 w - - 0 1";
const CURSED_ROOT: &str = "8/3B4/8/1R6/5r2/8/3K4/5k2 w - - 0 1";

fn with_cursed_win() -> io::Result<principal_variation::Tables> {
    principal_variation::Tables::open([
        syzygy_directory("").as_path(),
        syzygy_directory("cursed-win").as_path(),
    ])
}

fn options(probe_depth: u8, rule50: bool, limit: u8) -> principal_variation::TableOptions {
    principal_variation::TableOptions {
        probe_depth,
        rule50,
        limit,
    }
}

#[test]
fn without_the_fifty_move_rule_a_cursed_win_inside_the_search_scores_as_a_win() -> io::Result<()> {
    let start = chess_from_fen(CURSED_CAPTURE)?;
    let rule_on = with_cursed_win()?;
    let rule_off = with_cursed_win()?.with_options(options(1, false, 7));
    for looks_past in [false, true] {
        replay_with_tables(looks_past, &rule_on, &start, 2, 1, &["g7g5"])
            .map_err(io::Error::other)?;
        replay_with_tables(looks_past, &rule_off, &start, 2, 19_999, &["g7g5"])
            .map_err(io::Error::other)?;
        for (tables, wrong, right) in [(&rule_on, 19_999, 1), (&rule_off, 1, 19_999)] {
            assert_eq!(
                replay_with_tables(looks_past, tables, &start, 2, wrong, &["g7g5"]),
                Err(format!(
                    "{CURSED_CAPTURE}: principal variation ends at a table position after 1 \
                     plies, so the score is {right}, not {wrong}"
                ))
            );
        }
    }
    Ok(())
}

#[test]
fn without_the_fifty_move_rule_a_cursed_win_root_scores_as_a_win() -> io::Result<()> {
    let start = chess_from_fen(CURSED_ROOT)?;
    let rule_on = with_cursed_win()?;
    let rule_off = with_cursed_win()?.with_options(options(1, false, 7));
    for looks_past in [false, true] {
        for (tables, right, wrong) in [(&rule_on, 1, 20_000), (&rule_off, 20_000, 1)] {
            replay_with_tables(looks_past, tables, &start, 1, right, &["d2e3"])
                .map_err(io::Error::other)?;
            assert_eq!(
                replay_with_tables(looks_past, tables, &start, 1, wrong, &["d2e3"]),
                Err(format!(
                    "{CURSED_ROOT}: at a root the tables rank, d2e3 scores {right} (D154), \
                     not {wrong}"
                ))
            );
        }
    }
    Ok(())
}

#[test]
fn below_the_limit_or_the_probe_depth_a_position_is_no_table_position() -> io::Result<()> {
    let start = chess_from_fen(WON_CAPTURE)?;
    // d4e5 leaves 4 pieces. At depth 2 one ply of depth remains below it.
    for (probe_depth, limit, probed) in [
        (1, 7, true),
        (2, 7, true), // the limit exceeds the largest table: probe depth 0
        (2, 4, false),
        (1, 4, true),
        (1, 3, false),
        (1, 0, false),
    ] {
        let tables = principal_variation::Tables::open([syzygy_directory("").as_path()])?
            .with_options(options(probe_depth, true, limit));
        let result =
            principal_variation::verify_with_tables(&tables, &[], &start, 2, 19_999, ["d4e5"]);
        assert_eq!(
            result.is_ok(),
            probed,
            "SyzygyProbeDepth {probe_depth}, SyzygyProbeLimit {limit}: {result:?}"
        );
    }
    // With three plies below it, a probe depth of 2 reaches it.
    let tables = principal_variation::Tables::open([syzygy_directory("").as_path()])?
        .with_options(options(2, true, 4));
    principal_variation::verify_with_tables(&tables, &[], &start, 3, 19_999, ["d4e5"])
        .map_err(io::Error::other)
}

/// After c6c5 the evaluation is 107 for Black (pesto.py).
#[test]
fn a_root_with_more_pieces_than_the_limit_is_not_ranked_under_the_tables() -> io::Result<()> {
    more_pieces_than_the_limit(107)
}

fn more_pieces_than_the_limit(after_c6c5: i32) -> io::Result<()> {
    let start = chess_from_fen(RANKED_WON)?;
    let limited = principal_variation::Tables::open([syzygy_directory("").as_path()])?
        .with_options(options(1, true, 0));
    // The root is outside the probe limit. This line must reach the
    // searched depth, where the evaluation gives the score.
    assert_eq!(
        principal_variation::verify_with_tables(&limited, &[], &start, 2, 20_000, ["c6c5"]),
        Err(format!(
            "{RANKED_WON}: principal variation expected 2 plies, got 1"
        ))
    );
    principal_variation::verify_with_tables(&limited, &[], &start, 1, after_c6c5, ["c6c5"])
        .map_err(io::Error::other)
}

/// D155 (fisher-a2q.10 to fisher-a2q.12): the value a `setoption` gives one
/// of the three options. A value D156 rejects ends fisher, so only an
/// accepted one is kept.
fn track_table_option(
    options: &mut principal_variation::TableOptions,
    name: &str,
    option: &[&str],
) {
    let ["value", value] = option else {
        return;
    };
    let named = |expected: &str| name.eq_ignore_ascii_case(expected);
    if named("SyzygyProbeDepth") {
        let accepted = value.parse().ok().filter(|depth| (1..=100).contains(depth));
        options.probe_depth = accepted.unwrap_or(options.probe_depth);
    } else if named("SyzygyProbeLimit") {
        let accepted = value.parse().ok().filter(|limit| *limit <= 7);
        options.limit = accepted.unwrap_or(options.limit);
    } else if named("Syzygy50MoveRule") {
        options.rule50 = match value.to_ascii_lowercase().as_str() {
            "true" => true,
            "false" => false,
            _ => options.rule50,
        };
    }
}

// The review of #239: at a halfmove clock of 99 every root move of the
// cursed-win root reaches 100, and Syzygy50MoveRule changes the rank of d2e3,
// not only its score: Stockfish 19's root_probe takes it as a draw with the
// rule and probes DTZ without it (tbprobe.cpp line 1819), and root_probe_wdl
// takes it as a draw either way (line 1884). Without the DTZ file, the root
// at a clock of 0 keeps d2e3's cursed-win rank and shows it as a win only
// without the rule (line 1896).
const CURSED_ROOT_99: &str = "8/3B4/8/1R6/5r2/8/3K4/5k2 w - - 99 1";

#[test]
fn the_fifty_move_rule_option_decides_each_root_probe_as_stockfish_does() -> io::Result<()> {
    let wdl_only = || {
        principal_variation::Tables::open([
            syzygy_directory("").as_path(),
            syzygy_directory("cursed-win-wdl").as_path(),
        ])
    };
    let at_0 = chess_from_fen(CURSED_ROOT)?;
    let at_99 = chess_from_fen(CURSED_ROOT_99)?;
    let cases = [
        (with_cursed_win()?, true, &at_99, CURSED_ROOT_99, 0, 20_000),
        (with_cursed_win()?, false, &at_99, CURSED_ROOT_99, 20_000, 0),
        (wdl_only()?, true, &at_99, CURSED_ROOT_99, 0, 20_000),
        (wdl_only()?, false, &at_99, CURSED_ROOT_99, 0, 20_000),
        (wdl_only()?, true, &at_0, CURSED_ROOT, 1, 20_000),
        (wdl_only()?, false, &at_0, CURSED_ROOT, 20_000, 1),
    ];
    for (tables, rule50, start, fen, right, wrong) in cases {
        let tables = tables.with_options(options(1, rule50, 7));
        for looks_past in [false, true] {
            replay_with_tables(looks_past, &tables, start, 1, right, &["d2e3"])
                .map_err(io::Error::other)?;
            assert_eq!(
                replay_with_tables(looks_past, &tables, start, 1, wrong, &["d2e3"]),
                Err(format!(
                    "{fen}: at a root the tables rank, d2e3 scores {right} (D154), not {wrong}"
                )),
                "Syzygy50MoveRule {rule50}"
            );
        }
    }
    Ok(())
}

#[test]
fn rule_off_dtz_supplies_the_best_ranked_fallback_at_large_halfmove_clocks() -> io::Result<()> {
    let separator = if cfg!(windows) { ';' } else { ':' };
    for clock in [3_000_000_000_u64, u64::MAX] {
        // Astra's review of #240 reproduced f4c4 as the best ranked fallback.
        let transcript = format!(
            "> setoption name SyzygyPath value verification/fixtures/syzygy{separator}verification/fixtures/syzygy/cursed-win\n\
             < info string Found 36 WDL and 36 DTZ tablebase files (up to 5-man).\n\
             > setoption name Syzygy50MoveRule value false\n\
             > position fen 8/3B4/8/1R6/5r2/4K3/8/5k2 b - - {clock} 1\n\
             > go depth 0\n\
             < bestmove f4c4\n\
             > quit\n! exit\n"
        );
        run_transcript(
            "ranked fallback after a large halfmove clock",
            &transcript,
            HANG_TIMEOUT,
            Engine::start,
        )?;
    }
    Ok(())
}

#[test]
#[ignore = "reads generated position commands from stdin for the FEN comparison"]
fn fen_comparison_runner() -> io::Result<()> {
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut tokens = command_tokens(&line);
        if reference_command(&mut tokens) == Some("position") {
            match reference_position(tokens) {
                Ok(position) => writeln!(output, "@@ accept {}", position.fen())?,
                Err(reason) => writeln!(output, "@@ reject {reason:?}")?,
            }
        } else {
            writeln!(output, "@@ ignored")?;
        }
    }
    output.flush()
}

#[path = "staged/fisher_wrmg/mod.rs"]
mod remembered_mates;
