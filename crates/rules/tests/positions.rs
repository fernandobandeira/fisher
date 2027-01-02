use std::{
    collections::BTreeSet,
    fmt,
    io::{self, Write as _},
    ops::RangeInclusive,
    time::Instant,
};

use rules::{Color, Move, PieceKind, Position, Promotion, Square};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, uci::UciMove};

const PERFT: &str = include_str!("../../../verification/expectations/perft/perft.epd");
const STAGED_MOVES: &str =
    include_str!("../../../verification/expectations/legal-move-order/moves.tsv");

fn perft_positions() -> impl Iterator<Item = (&'static str, &'static str)> {
    PERFT.lines().filter_map(|line| {
        if line.trim().starts_with('#') {
            return None;
        }
        line.split_once(';')
            .map(|(fen, depths)| (fen.trim(), depths))
    })
}

fn published_perft_count(
    fen: &str,
    counts: &str,
    depth: u8,
) -> Result<u128, Box<dyn std::error::Error>> {
    Ok(counts
        .split(';')
        .filter_map(|count| count.trim().split_once(' '))
        .find_map(|(label, count)| {
            (label.strip_prefix('D')?.parse::<u8>().ok()? == depth).then_some(count)
        })
        .ok_or_else(|| format!("no published perft at depth {depth} for {fen}"))?
        .parse::<u128>()?)
}

fn reference_games(
    start: &Chess,
    seeds: RangeInclusive<u64>,
    mut visit: impl FnMut(&Chess, Option<shakmaty::Move>),
) -> Result<(), Box<dyn std::error::Error>> {
    for seed in seeds {
        reference_game(start, seed, |position, chosen| {
            visit(position, chosen);
            Ok(())
        })?;
    }
    Ok(())
}

fn reference_game(
    start: &Chess,
    mut seed: u64,
    mut visit: impl FnMut(&Chess, Option<shakmaty::Move>) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut position = start.clone();
    for _ in 0..128 {
        let moves = position.legal_moves();
        if moves.is_empty() {
            return visit(&position, None);
        }
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let count = u64::try_from(moves.len())?;
        let index = usize::try_from((seed >> 32) % count)?;
        let chosen = moves.get(index).copied().ok_or("missing reference move")?;
        visit(&position, Some(chosen))?;
        position = position.play(chosen)?;
    }
    visit(&position, None)
}

#[test]
fn starting_position_matches_reference_fen() {
    let initial = Fen::from_position(&Chess::default(), EnPassantMode::Always).to_string();
    assert_eq!(Position::starting().to_fen(), initial);
}

#[test]
fn side_to_move_and_pieces_match_shakmaty() {
    let start = Chess::default();
    let next = start
        .clone()
        .play("e2e4".parse::<UciMove>().unwrap().to_move(&start).unwrap())
        .unwrap();
    for (reference, expected_color) in [(start, Color::White), (next, Color::Black)] {
        let fen = Fen::from_position(&reference, EnPassantMode::Always).to_string();
        let position = Position::from_fen(&fen).unwrap();
        assert_eq!(position.side_to_move(), expected_color);
        for square in Square::all() {
            let reference_square = square.to_string().parse().unwrap();
            let expected = reference.board().piece_at(reference_square).map(|piece| {
                let kind = match piece.role {
                    shakmaty::Role::Pawn => PieceKind::Pawn,
                    shakmaty::Role::Knight => PieceKind::Knight,
                    shakmaty::Role::Bishop => PieceKind::Bishop,
                    shakmaty::Role::Rook => PieceKind::Rook,
                    shakmaty::Role::Queen => PieceKind::Queen,
                    shakmaty::Role::King => PieceKind::King,
                };
                (piece.color.is_white(), kind)
            });
            let piece = position
                .piece_at(square)
                .map(|piece| (piece.color() == Color::White, piece.kind()));
            assert_eq!(piece, expected, "{fen} on {square}");
        }
    }
}

#[test]
fn canonical_fen_round_trips() {
    for (fen, _) in perft_positions() {
        assert_eq!(Position::from_fen(fen).unwrap().to_fen(), fen);
    }
    reference_games(&Chess::default(), 1..=8, |position, _| {
        let fen = Fen::from_position(position, EnPassantMode::Always).to_string();
        assert_eq!(Position::from_fen(&fen).unwrap().to_fen(), fen);
    })
    .unwrap();
}

#[test]
fn leading_zeroes_in_the_halfmove_clock_are_accepted() {
    let (fen, _) = perft_positions().next().unwrap();
    let alternate = fen.replacen(" 0 1", " 00 1", 1);
    assert_ne!(alternate, fen);
    assert_eq!(Position::from_fen(&alternate).unwrap().to_fen(), fen);
}

#[test]
fn halfmove_clock_matches_shakmaty() {
    reference_games(&Chess::default(), 1..=8, |reference, chosen| {
        let fen = Fen::from_position(reference, EnPassantMode::Always).to_string();
        let position = Position::from_fen(&fen).unwrap();
        assert_eq!(
            position.halfmove_clock(),
            u64::from(reference.halfmoves()),
            "{fen}"
        );
        if let Some(chosen) = chosen {
            let uci = UciMove::from_standard(chosen).to_string();
            let movement = position
                .legal_moves()
                .into_iter()
                .find(|movement| uci_move(*movement) == uci)
                .unwrap();
            let next = position.play(movement).unwrap();
            let expected = reference.clone().play(chosen).unwrap().halfmoves();
            assert_eq!(next.halfmove_clock(), u64::from(expected), "{fen} + {uci}");
        }
    })
    .unwrap();
}

#[test]
fn en_passant_square_matches_shakmaty() -> Result<(), Box<dyn std::error::Error>> {
    // In perft position 3 after e2e4, fxe3 would expose the black king to
    // the rook on b4. Keep this case even if the random walks change.
    let fen = "8/2p5/3p4/KP5r/1R2Pp1k/8/6P1/8 b - e3 0 1";
    let reference = fen
        .parse::<Fen>()?
        .into_position::<Chess>(CastlingMode::Standard)?;
    compare_en_passant_square(&Position::from_fen(fen)?, &reference);
    compare_position_state_on_reference_games(compare_en_passant_square)
}

fn compare_en_passant_square(position: &Position, reference: &Chess) {
    assert_eq!(
        position
            .en_passant_square()
            .map(|square| square.to_string()),
        reference
            .ep_square(EnPassantMode::Legal)
            .map(|square| square.to_string()),
        "{}",
        Fen::from_position(reference, EnPassantMode::Always)
    );
}

#[test]
fn castling_rights_match_shakmaty() -> Result<(), Box<dyn std::error::Error>> {
    // A rook, a promoting pawn, and a bishop each capture a rook that still
    // has its castling right.
    for (fen, uci) in [
        ("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", "a1a8"),
        ("r3k2r/6P1/8/8/8/8/8/R3K2R w KQkq - 0 1", "g7h8q"),
        ("r3k3/8/8/8/8/8/6B1/4K3 w q - 0 1", "g2a8"),
    ] {
        let position = Position::from_fen(fen)?;
        let reference = fen
            .parse::<Fen>()?
            .into_position::<Chess>(CastlingMode::Standard)?;
        let movement = position
            .legal_moves()
            .into_iter()
            .find(|movement| uci_move(*movement) == uci)
            .ok_or_else(|| format!("missing move {uci} at {fen}"))?;
        let reference_move = uci.parse::<UciMove>()?.to_move(&reference)?;
        compare_castling_rights(
            &position.play(movement).ok_or("expected legal move")?,
            &reference.play(reference_move)?,
            format_args!("{fen} + {uci}"),
        );
    }

    compare_position_state_on_reference_games(|position, reference| {
        compare_castling_rights(
            position,
            reference,
            format_args!("{}", Fen::from_position(reference, EnPassantMode::Always)),
        );
    })
}

fn compare_castling_rights(position: &Position, reference: &Chess, context: fmt::Arguments<'_>) {
    let mut actual: Vec<_> = position
        .castling_rights()
        .map(|square| square.to_string())
        .collect();
    let mut expected: Vec<_> = reference
        .castles()
        .castling_rights()
        .into_iter()
        .map(|square| square.to_string())
        .collect();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "castling rights at {context}");
}

fn compare_position_state_on_reference_games(
    compare: impl Fn(&Position, &Chess),
) -> Result<(), Box<dyn std::error::Error>> {
    for (index, (fen, _)) in perft_positions().enumerate() {
        let start = fen
            .parse::<Fen>()?
            .into_position::<Chess>(CastlingMode::Standard)?;
        let seeds = if index == 0 {
            1..=21
        } else {
            SEEDS_FROM_PUBLISHED_POSITIONS
        };
        for seed in seeds {
            let mut position = Position::from_fen(fen)?;
            reference_game(&start, seed, |reference, chosen| {
                compare(&position, reference);
                if let Some(chosen) = chosen {
                    let uci = UciMove::from_standard(chosen).to_string();
                    let movement = position
                        .legal_moves()
                        .into_iter()
                        .find(|movement| uci_move(*movement) == uci)
                        .ok_or_else(|| format!("missing move {uci} at {}", position.to_fen()))?;
                    position = position.play(movement).ok_or("expected legal move")?;
                }
                Ok(())
            })?;
        }
    }
    Ok(())
}

#[test]
fn insufficient_material_matches_shakmaty() -> io::Result<()> {
    // Start some games with two bishops on squares of one color, bishops on
    // squares of both colors, or a bishop and a knight. The published positions
    // reach few positions with only these piece kinds.
    let positions_with_few_pieces = [
        "8/6bk/8/8/8/8/1B6/3K4 w - - 0 1",
        "8/5b1k/8/8/8/8/1B6/3K4 w - - 0 1",
        "8/5n1k/8/8/8/8/1B6/3K4 w - - 0 1",
    ];
    let mut positions = 0;
    let mut insufficient = 0;
    for fen in perft_positions()
        .map(|(fen, _)| fen)
        .chain(positions_with_few_pieces)
    {
        let start = fen
            .parse::<Fen>()
            .unwrap()
            .into_position::<Chess>(CastlingMode::Standard)
            .unwrap();
        reference_games(&start, 1..=32, |reference, _| {
            let fen = Fen::from_position(reference, EnPassantMode::Always).to_string();
            let position = Position::from_fen(&fen).unwrap();
            let expected = reference.is_insufficient_material();
            assert_eq!(position.is_insufficient_material(), expected, "{fen}");
            positions += 1;
            insufficient += usize::from(expected);
        })
        .unwrap();
    }
    assert!(insufficient > 0, "no position had insufficient material");
    assert!(
        insufficient < positions,
        "every position had insufficient material"
    );
    writeln!(
        io::stdout().lock(),
        "{insufficient} of {positions} positions had insufficient material"
    )
}

#[test]
fn the_fen_reader_matches_staged_fen_verdicts() -> Result<(), String> {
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
        assert_eq!(Position::from_fen(fen).is_ok(), expected, "{id}: {fen}");
    }
    Ok(())
}

#[test]
fn rejected_fens_identify_the_problem() {
    for (fen, problem) in [
        ("8/8/8/8/8/8/8/8 w - - 0", "six fields"),
        ("4k3/8/8/8/8/8/8/4Z3 w - - 0 1", "piece letter"),
        ("4k3/8/8/8/8/8/8/4K2 w - - 0 1", "eight files"),
        ("4k3/8/8/8/8/8/8/8K w - - 0 1", "eight files"),
        ("4k3/8/8/8/8/8/8/4K3/8 w - - 0 1", "eight ranks"),
        ("4k3/8/8/8/8/8/8/4K3 x - - 0 1", "side to move"),
        ("4k3/8/8/8/8/8/8/4K3 w X - 0 1", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/4K2R w KK - 0 1", "duplicates"),
        ("4k3/8/8/8/8/8/8/4K2R w H - 0 1", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/4K3 w - z6 0 1", "invalid en passant"),
        ("4k3/8/8/8/8/8/8/4K3 w - a3 0 1", "wrong rank"),
        ("4k3/3p4/8/3p4/8/8/8/4K3 w - d6 0 1", "en passant"),
        ("4k3/8/8/8/4P3/4n3/8/4K3 b - e3 0 1", "en passant"),
        ("4k3/8/8/8/8/8/8/4K3 w - d6 0 1", "en passant"),
        ("4k3/8/8/3P4/8/8/8/4K3 w - d6 0 1", "en passant"),
        ("4k3/8/8/8/8/8/8/4K3 w - - +0 1", "halfmove clock"),
        ("4k3/8/8/8/8/8/8/4K3 w - - 0 +1", "fullmove number"),
        ("4k3/8/8/8/8/8/8/4K3 w - - x 1", "halfmove clock"),
        ("4k3/8/8/8/8/8/8/4K3 w - - 0 0", "fullmove number"),
        ("4k3/8/8/8/8/8/8/8 w - - 0 1", "one king for White"),
        ("k3k3/8/8/8/8/8/8/4K3 w - - 0 1", "one king for Black"),
        ("4k3/8/8/8/8/8/8/P3K3 w - - 0 1", "pawn on rank"),
        ("P3k3/8/8/8/8/8/8/4K3 w - - 0 1", "pawn on rank"),
        // Stockfish 19 rejects both boards (fisher-2ou).
        ("4k3/8/8/8/8/P7/PPPPPPPP/4K2R w K - 0 1", "eight pawns"),
        ("4k3/pppppppp/p7/8/8/8/8/4K3 b - - 0 1", "eight pawns"),
        ("4k3/4K3/8/8/8/8/8/8 w - - 0 1", "adjacent kings"),
        ("4k3/8/8/8/8/8/8/4K3 w K - 0 1", "home squares"),
        ("4k3/8/8/8/8/8/8/3K3R w K - 0 1", "home squares"),
        ("4k3/8/8/8/8/8/8/4RK2 w - - 0 1", "in check"),
    ] {
        let error = Position::from_fen(fen).unwrap_err().to_string();
        assert!(error.contains(problem), "{fen}: {error}");
    }
}

#[test]
fn legal_moves_and_resulting_positions_match_reference_games() {
    let mut king_in_check = false;
    let mut king_beside_other_king = false;
    let mut played_en_passant = false;
    let mut played_castling = false;
    let mut played_promotion = false;
    let mut compare = |reference: &Chess, chosen: Option<shakmaty::Move>| {
        king_in_check |= reference.is_check();
        king_beside_other_king |= king_can_step_beside_other_king_on_rank_or_file(reference);
        compare_with_reference(reference).unwrap();
        if let Some(chosen) = chosen {
            played_en_passant |= chosen.is_en_passant();
            played_castling |= chosen.is_castle();
            played_promotion |= chosen.is_promotion();
        }
    };
    // Seed 17 gives the first castle. Seed 21 gives the first en passant capture.
    reference_games(&Chess::default(), 1..=21, &mut compare).unwrap();
    // Games from the starting position never let a king step beside the other
    // king on its rank or file. Games from the other published positions do.
    // The first published position is the starting position, so skip it.
    for (fen, _) in perft_positions().skip(1) {
        let start = fen
            .parse::<Fen>()
            .unwrap()
            .into_position::<Chess>(CastlingMode::Standard)
            .unwrap();
        reference_games(&start, SEEDS_FROM_PUBLISHED_POSITIONS, &mut compare).unwrap();
    }
    assert!(king_in_check, "no position had the king in check");
    assert!(
        king_beside_other_king,
        "no position let a king step beside the other king on its rank or file"
    );
    assert!(played_en_passant, "no en passant capture was played");
    assert!(played_castling, "no castle was played");
    assert!(played_promotion, "no promotion was played");
}

#[test]
fn terminal_positions_match_shakmaty_on_staged_and_supplemental_positions() {
    let staged: Vec<_> = STAGED_MOVES
        .lines()
        .filter_map(|line| line.strip_prefix("position\t"))
        .map(|record| {
            let (name, rest) = record.split_once('\t').unwrap();
            let (fen, _) = rest.split_once('\t').unwrap();
            (name, fen)
        })
        .collect();
    assert_eq!(
        staged.len(),
        380,
        "positions staged in legal-move-order/moves.tsv"
    );
    // FENs from the independent preparation in fisher-8mk.9. Shakmaty supplies
    // the legal moves for each position, including positions with a single move.
    let supplemental = [
        ("no-legal-move", "7k/8/8/p7/P7/5p1p/5P1P/6BK w - - 0 1"),
        ("only-losing-capture", "B1k5/1p6/8/8/8/8/2q5/K7 w - - 1 2"),
        ("only-quiet-move", "6bk/5p1p/5P1P/8/8/p1p5/P7/K7 b - - 0 1"),
        ("only-en-passant", "8/8/4p3/3pP3/8/1b6/2k5/K7 w - d6 0 1"),
        ("only-en-passant-black", "8/8/8/8/pP6/k7/8/KR6 b - b3 0 1"),
        ("only-double-push", "K7/1p6/2k1p3/2P1Q3/B7/8/8/8 b - - 0 1"),
        ("only-in-double-check", "R6k/6Q1/8/5K2/p7/8/8/8 b - - 0 1"),
        ("mate-at-clock-100", "R5k1/8/6K1/8/8/8/8/8 b - - 100 71"),
        (
            "fifty-with-a-move",
            "1Nk5/K2p4/3P4/8/1p6/1P3p2/8/8 w - - 100 80",
        ),
        ("insufficient-with-moves", "8/8/4k3/8/8/3K4/5B2/8 w - - 0 1"),
        (
            "stale-pinned-knight",
            "k7/8/8/1p1p1p2/1P1P1P2/1P1P1P1p/1P5P/r5NK w - - 0 1",
        ),
        (
            "stale-illegal-en-passant",
            "7b/8/4p3/3pP3/8/1b6/2k5/K7 w - d6 0 1",
        ),
        ("only-pinned-capture", "kb6/8/8/8/8/7p/8/5rRK w - - 0 1"),
    ];
    for (name, fen) in staged.into_iter().chain(supplemental) {
        let reference = fen
            .parse::<Fen>()
            .unwrap()
            .into_position::<Chess>(CastlingMode::Standard)
            .unwrap();
        let position = Position::from_fen(fen).unwrap();
        assert_eq!(
            position.is_terminal(),
            reference.legal_moves().is_empty(),
            "{name}: terminal position at {fen}",
        );
        compare_captures_and_queen_promotions(&position, &reference);
    }
}

#[test]
fn captures_and_queen_promotions_keep_the_staged_move_order() {
    let staged = STAGED_MOVES.split("\nposition\t").skip(1);
    assert_eq!(staged.clone().count(), 380);
    for record in staged {
        let mut lines = record.lines();
        let mut header = lines.next().unwrap().split('\t');
        let name = header.next().unwrap();
        let fen = header.next().unwrap();
        let pieces = fen_pieces(fen);
        let expected: Vec<_> = lines
            .map(|line| {
                let mut fields = line.split('\t');
                assert_eq!(fields.next(), Some("move"));
                (fields.next().unwrap(), fields.next().unwrap())
            })
            .filter(|&(uci, successor)| fen_pieces(successor) + 1 == pieces || uci.ends_with('q'))
            .map(|(uci, _)| uci)
            .collect();
        let position = Position::from_fen(fen).unwrap();
        let actual: Vec<_> = position
            .legal_captures_and_queen_promotions()
            .into_iter()
            .map(uci_move)
            .collect();
        assert_eq!(actual, expected, "{name}: {fen}");
    }
}

fn fen_pieces(fen: &str) -> usize {
    fen.bytes()
        .take_while(|&byte| byte != b' ')
        .filter(u8::is_ascii_alphabetic)
        .count()
}

#[test]
fn captures_and_queen_promotions_match_reference_games() -> Result<(), Box<dyn std::error::Error>> {
    reference_games(&Chess::default(), 1..=21, |reference, _| {
        let fen = Fen::from_position(reference, EnPassantMode::Always).to_string();
        let position = Position::from_fen(&fen).unwrap();
        compare_captures_and_queen_promotions(&position, reference);
    })
}

fn compare_captures_and_queen_promotions(position: &Position, reference: &Chess) {
    let mut selected: BTreeSet<_> = reference
        .legal_moves()
        .into_iter()
        .filter(|movement| {
            movement.is_capture() || movement.promotion() == Some(shakmaty::Role::Queen)
        })
        .map(|movement| UciMove::from_standard(movement).to_string())
        .collect();
    let expected: Vec<_> = position
        .legal_moves()
        .into_iter()
        .filter(|&movement| selected.remove(&uci_move(movement)))
        .collect();
    assert!(
        selected.is_empty(),
        "missing legal moves {selected:?} at {}",
        position.to_fen()
    );
    assert_eq!(
        position.legal_captures_and_queen_promotions(),
        expected,
        "{}",
        position.to_fen(),
    );
}

/// Few seeds, because `scripts/check` runs this on every commit.
const SEEDS_FROM_PUBLISHED_POSITIONS: RangeInclusive<u64> = 1..=4;

/// Whether the king of the side to move could step onto a square beside the
/// other king on its rank or file, a move the rules forbid.
fn king_can_step_beside_other_king_on_rank_or_file(reference: &Chess) -> bool {
    let kings = reference.board().kings();
    let (Some(king), Some(other_king)) = (
        (kings & reference.us()).first(),
        (kings & reference.them()).first(),
    ) else {
        return false;
    };
    shakmaty::attacks::king_attacks(king)
        .without(reference.us())
        .into_iter()
        .any(|square| {
            square.file().distance(other_king.file()) + square.rank().distance(other_king.rank())
                == 1
        })
}

#[test]
#[ignore = "Set FISHER_REFERENCE_SEEDS to the first and last seeds, comma-separated, and run in release mode"]
fn reference_games_at_selected_seeds() -> Result<(), Box<dyn std::error::Error>> {
    let seeds = std::env::var("FISHER_REFERENCE_SEEDS")
        .map_err(|error| format!("FISHER_REFERENCE_SEEDS must be set to first,last: {error}"))?;
    let (first, last) = seed_range(&seeds)?;

    let starts: Vec<_> = perft_positions()
        .map(|(fen, _)| {
            let start = fen
                .parse::<Fen>()
                .unwrap()
                .into_position::<Chess>(CastlingMode::Standard)
                .unwrap();
            (fen, start)
        })
        .collect();
    let report_each_seed =
        std::env::var_os("FISHER_REFERENCE_REPORT_EACH_SEED").is_some_and(|value| value == "1");
    let mut output = io::stdout().lock();
    let mut counts = GameCounts::default();
    for seed in first..=last {
        for (fen, start) in &starts {
            compare_reference_game(fen, start, seed, &mut counts)?;
        }
        if report_each_seed {
            writeln!(output, "Through seed {seed}: {counts}")?;
        }
    }
    assert!(counts.positions > 0, "no positions compared");
    writeln!(output, "{counts}")?;
    Ok(())
}

fn seed_range(seeds: &str) -> Result<(u64, u64), String> {
    let invalid = || {
        format!(
            "invalid FISHER_REFERENCE_SEEDS {seeds:?}; expected first,last as unsigned integers"
        )
    };
    let (first, last) = seeds.split_once(',').ok_or_else(invalid)?;
    let first = first.parse().map_err(|_| invalid())?;
    let last = last.parse().map_err(|_| invalid())?;
    if first > last {
        return Err(format!(
            "empty FISHER_REFERENCE_SEEDS range {seeds:?}; first seed must be at most the last seed"
        ));
    }
    Ok((first, last))
}

#[derive(Default)]
struct GameCounts {
    games: u64,
    positions: u64,
    in_check: u64,
    en_passant: u64,
    castles: u64,
    promotions: u64,
}

impl GameCounts {
    fn played(&mut self, movement: shakmaty::Move) {
        self.en_passant += u64::from(movement.is_en_passant());
        self.castles += u64::from(movement.is_castle());
        self.promotions += u64::from(movement.is_promotion());
    }
}

impl fmt::Display for GameCounts {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "{} games completed, {} positions compared, {} in check, {} en passant captures, {} castles, {} promotions played",
            self.games,
            self.positions,
            self.in_check,
            self.en_passant,
            self.castles,
            self.promotions
        )
    }
}

fn compare_reference_game(
    fen: &str,
    start: &Chess,
    seed: u64,
    counts: &mut GameCounts,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut moves = Vec::new();
    reference_game(start, seed, |position, chosen| {
        let replay = GameReplay {
            fen,
            seed,
            moves: &moves,
            counts,
            position,
        };
        compare_with_reference(position).map_err(|error| format!("{error}{replay}"))?;
        drop(replay);
        counts.positions += 1;
        counts.in_check += u64::from(position.is_check());
        if let Some(chosen) = chosen {
            counts.played(chosen);
            moves.push(UciMove::from_standard(chosen));
        }
        Ok(())
    })?;
    counts.games += 1;
    Ok(())
}

struct GameReplay<'a> {
    fen: &'a str,
    seed: u64,
    moves: &'a [UciMove],
    counts: &'a GameCounts,
    position: &'a Chess,
}

impl fmt::Display for GameReplay<'_> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "\nPosition FEN: {}\nStarting FEN: {}\nSeed: {}\nMoves:",
            Fen::from_position(self.position, EnPassantMode::Always),
            self.fen,
            self.seed
        )?;
        for movement in self.moves {
            write!(output, " {movement}")?;
        }
        write!(
            output,
            "\n{}\nRecord the revision used to build this test (`git rev-parse HEAD` at build time).",
            self.counts
        )
    }
}

impl Drop for GameReplay<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            // Preserve the original panic even if writing the replay fails.
            drop(writeln!(io::stderr().lock(), "{self}"));
        }
    }
}

fn compare_with_reference(reference: &Chess) -> Result<(), Box<dyn std::error::Error>> {
    let fen = Fen::from_position(reference, EnPassantMode::Always).to_string();
    let position = Position::from_fen(&fen).map_err(|error| format!("{error} at {fen}"))?;
    assert_eq!(position.is_in_check(), reference.is_check(), "{fen}");
    let mut actual: Vec<_> = position
        .legal_moves()
        .into_iter()
        .map(|movement| (uci_move(movement), movement))
        .collect();
    let mut expected: Vec<_> = reference
        .legal_moves()
        .into_iter()
        .map(|movement| (UciMove::from_standard(movement).to_string(), movement))
        .collect();
    assert_eq!(
        position.is_terminal(),
        expected.is_empty(),
        "terminal position at {fen}"
    );
    actual.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    expected.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    assert_eq!(
        actual.len(),
        expected.len(),
        "legal move count at {fen}\nFisher: {:?}\nShakmaty: {:?}",
        actual.iter().map(|(uci, _)| uci).collect::<Vec<_>>(),
        expected.iter().map(|(uci, _)| uci).collect::<Vec<_>>(),
    );

    for ((actual_uci, movement), (expected_uci, expected_move)) in actual.into_iter().zip(expected)
    {
        assert_eq!(actual_uci, expected_uci, "legal moves differ at {fen}");
        let next = reference
            .clone()
            .play(expected_move)
            .map_err(|error| format!("{error} at {fen} + {actual_uci}"))?;
        let after_move = position.play(movement).ok_or("expected legal move")?;
        compare_castling_rights(&after_move, &next, format_args!("{fen} + {actual_uci}"));
        let expected_fen = Fen::from_position(&next, EnPassantMode::Always).to_string();
        assert_eq!(after_move.to_fen(), expected_fen, "{fen} + {actual_uci}");

        assert_eq!(
            position.legal_move(movement.from(), movement.to(), movement.promotion()),
            Some(movement),
            "move lookup at {fen} + {actual_uci}"
        );
    }
    Ok(())
}

#[test]
fn illegal_uci_moves_have_no_match() {
    let initial = Fen::from_position(&Chess::default(), EnPassantMode::Always).to_string();
    for (case, fen, from, to) in [
        ("three-square pawn advance", initial.as_str(), "e2", "e5"),
        ("empty origin square", initial.as_str(), "e3", "e4"),
        (
            "missing promotion piece",
            "8/P7/8/8/8/6q1/5k2/7K w - - 0 1",
            "a7",
            "a8",
        ),
        (
            "en passant exposing the king",
            "k7/8/8/r4pPK/8/8/8/8 w - f6 0 1",
            "g5",
            "f6",
        ),
    ] {
        let reference = fen
            .parse::<Fen>()
            .unwrap()
            .into_position::<Chess>(CastlingMode::Standard)
            .unwrap();
        let notation = format!("{from}{to}");
        let uci = notation.parse::<UciMove>().unwrap();
        assert!(
            uci.to_move(&reference).is_err(),
            "{case}: {fen} + {notation}"
        );

        let position = Position::from_fen(fen).unwrap();
        assert!(
            position
                .legal_move(
                    Square::parse(from).unwrap(),
                    Square::parse(to).unwrap(),
                    None
                )
                .is_none(),
            "{case}: {fen} + {notation}"
        );
    }
}

fn uci_move(movement: Move) -> String {
    let promotion = match movement.promotion() {
        Some(Promotion::Knight) => "n",
        Some(Promotion::Bishop) => "b",
        Some(Promotion::Rook) => "r",
        Some(Promotion::Queen) => "q",
        None => "",
    };
    format!("{}{}{promotion}", movement.from(), movement.to())
}

#[test]
fn shallow_perft_matches_published_counts() {
    // Position 2 reaches castling and en passant at these depths.
    // Position 4 also reaches promotion.
    check_perft(&[3, 2, 3, 2, 3, 3], io::sink()).unwrap();
}

#[test]
#[ignore = "Set FISHER_PERFT_DEPTHS to six comma-separated depths and run in release mode"]
fn perft_at_selected_depths() {
    let depths: Vec<u8> = std::env::var("FISHER_PERFT_DEPTHS")
        .unwrap()
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .unwrap();
    check_perft(&depths, io::stdout().lock()).unwrap();
}

fn check_perft(
    depths: &[u8],
    mut output: impl io::Write,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        perft_positions().count(),
        depths.len(),
        "depths per position"
    );
    for (index, ((fen, counts), &depth)) in perft_positions().zip(depths).enumerate() {
        let expected = published_perft_count(fen, counts, depth)?;
        let position = Position::from_fen(fen)?;
        let start = Instant::now();
        let actual = perft(&position, depth);
        writeln!(
            output,
            "Position {} D{depth} {actual} in {:.3}s",
            index + 1,
            start.elapsed().as_secs_f64()
        )?;
        assert_eq!(actual, expected, "perft at depth {depth} for {fen}");
    }
    Ok(())
}

fn perft(position: &Position, depth: u8) -> u128 {
    if depth == 0 {
        return 1;
    }
    let moves = position.legal_moves();
    if depth == 1 {
        return moves.into_iter().map(|_| 1_u128).sum();
    }
    moves
        .into_iter()
        .map(|movement| {
            perft(
                &position
                    .play(movement)
                    .unwrap_or_else(|| unreachable!("generated move must be legal")),
                depth - 1,
            )
        })
        .sum()
}
