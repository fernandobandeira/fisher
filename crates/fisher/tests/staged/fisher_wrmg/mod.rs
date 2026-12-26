use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    process::Command,
    time::Instant,
};

use shakmaty::{Position as _, uci::UciMove};

use super::{
    Engine, HANG_TIMEOUT, Tracked, TranscriptIo, bestmove_words, checked_score,
    principal_variation, reference_move, reference_position, repository_root, score_matches,
    search_info,
};

macro_rules! evidence {
    ($file:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../verification/expectations/fisher-wrmg/",
            $file
        ))
    };
}

const SESSIONS: &str = evidence!("sessions.tsv");
const ROOT_MOVES: &str = evidence!("root-mates.tsv");
const CLAIMS: &str = evidence!("claims.tsv");

struct Case(BTreeMap<&'static str, &'static str>);

impl Case {
    fn field(&self, name: &str) -> &'static str {
        self.0
            .get(name)
            .copied()
            .unwrap_or_else(|| unreachable!("missing staged field {name}"))
    }
}

fn cases(data: &'static str) -> impl Iterator<Item = Case> {
    let mut lines = data.lines().filter(|line| !line.starts_with('#'));
    let fields: Vec<_> = lines.next().unwrap_or_default().split('\t').collect();
    lines.map(move |line| {
        let values: Vec<_> = line.split('\t').collect();
        assert_eq!(values.len(), fields.len(), "{line}");
        Case(fields.iter().copied().zip(values).collect())
    })
}

fn tracked(command: &str) -> io::Result<Tracked> {
    let mut words = command.split_whitespace();
    if words.next() != Some("position") {
        return Err(io::Error::other(format!(
            "expected a position command: {command}"
        )));
    }
    reference_position(words).map_err(io::Error::other)
}

fn option<'a>(command: &'a str, key: &str) -> io::Result<&'a str> {
    command
        .split_whitespace()
        .skip_while(|word| *word != key)
        .nth(1)
        .ok_or_else(|| io::Error::other(format!("missing {key} in {command}")))
}

fn mate_distance(mate: i16) -> io::Result<i16> {
    let plies = 2 * i32::from(mate) - i32::from(mate.is_positive());
    let distance = u8::try_from(plies.unsigned_abs())
        .ok()
        .filter(|distance| *distance != 0)
        .ok_or_else(|| io::Error::other(format!("invalid mate distance {mate}")))?;
    Ok(i16::from(distance) * mate.signum())
}

fn mate_number(score: &str) -> io::Result<i16> {
    score
        .strip_prefix("mate ")
        .ok_or_else(|| io::Error::other(format!("invalid mate score {score}")))?
        .parse()
        .map_err(io::Error::other)
}

enum Distance {
    Mate(i16),
    Draw,
    NoneWithin(u16),
}

struct Root {
    name: &'static str,
    position: Tracked,
    legal: BTreeMap<&'static str, Distance>,
    eligible: BTreeSet<&'static str>,
}

fn staged_places() -> io::Result<BTreeMap<&'static str, Root>> {
    let sessions: Vec<_> = cases(SESSIONS).collect();
    let mut roots: BTreeMap<&str, Root> = BTreeMap::new();
    for case in cases(ROOT_MOVES) {
        let name = case.field("root");
        if !roots.contains_key(name) {
            let fen = base_fen(&sessions, name)?;
            let position = tracked(&format!("position fen {fen} moves {}", case.field("moves")))?;
            roots.insert(
                name,
                Root {
                    name,
                    position,
                    legal: BTreeMap::new(),
                    eligible: BTreeSet::new(),
                },
            );
        }
        let root = roots
            .get_mut(name)
            .ok_or_else(|| io::Error::other("missing staged root"))?;
        // All cases for a root must name the same played moves.
        let fen = base_fen(&sessions, name)?;
        same_position(
            &root.position,
            &tracked(&format!("position fen {fen} moves {}", case.field("moves")))?,
        )?;
        let movement = case.field("root_move");
        let distance = distance(&case)?;
        assert!(
            root.legal.insert(movement, distance).is_none(),
            "{name} duplicate {movement}"
        );
        if case.field("eligible") == "yes" {
            root.eligible.insert(movement);
        }
    }
    for root in roots.values() {
        let actual: BTreeSet<_> = root
            .position
            .chess
            .legal_moves()
            .into_iter()
            .map(|movement| UciMove::from_standard(movement).to_string())
            .collect();
        assert!(
            actual
                .iter()
                .map(String::as_str)
                .eq(root.legal.keys().copied()),
            "{}: staged root moves differ from legal moves",
            root.name
        );
        assert!(
            !root.eligible.is_empty(),
            "{}: no eligible moves",
            root.name
        );
    }
    Ok(roots)
}

fn root_named<'a>(roots: &'a BTreeMap<&str, Root>, name: &str) -> io::Result<&'a Root> {
    roots
        .get(name)
        .ok_or_else(|| io::Error::other(format!("missing staged root {name}")))
}

fn distance(case: &Case) -> io::Result<Distance> {
    let name = case.field("root");
    let movement = case.field("root_move");
    match case.field("shortest_plies") {
        "draw" => Ok(Distance::Draw),
        none if none.starts_with("none-") => Ok(Distance::NoneWithin(
            none.split_once('-')
                .map_or("", |(_, length)| length)
                .parse()
                .map_err(io::Error::other)?,
        )),
        plies => {
            let plies = plies.parse().map_err(io::Error::other)?;
            assert_eq!(
                plies,
                mate_distance(mate_number(case.field("uci"))?)?,
                "{name} {movement}"
            );
            Ok(Distance::Mate(plies))
        }
    }
}

fn base_fen(sessions: &[Case], name: &str) -> io::Result<&'static str> {
    // These roots follow defences from the same supplied FEN as black or third.
    let owner = match name {
        "after-defence" | "after-defence-short" => "black",
        "after-third-defence" => "third",
        _ => name,
    };
    let command = sessions
        .iter()
        .find_map(|case| {
            if case.field("root") == owner {
                Some(case.field("position"))
            } else if case.field("earlier_root") == owner {
                Some(case.field("earlier_position"))
            } else {
                None
            }
        })
        .ok_or_else(|| io::Error::other(format!("no staged FEN for {name}")))?;
    command
        .strip_prefix("position fen ")
        .and_then(|rest| rest.split_once(" moves "))
        .map(|(fen, _)| fen)
        .ok_or_else(|| io::Error::other(format!("missing FEN in {command}")))
}

fn same_position(expected: &Tracked, actual: &Tracked) -> io::Result<()> {
    if expected.fen() == actual.fen() && expected.earlier == actual.earlier {
        Ok(())
    } else {
        Err(io::Error::other(
            "position or earlier positions differ from the staged root",
        ))
    }
}

fn judge(root: &Root, place: u8, movement: &str, mate: i16) -> io::Result<bool> {
    let plies = mate_distance(mate)?;
    if !root.eligible.contains(movement) {
        return Ok(false);
    }
    let candidates: Vec<_> = if place == 1 && mate < 0 {
        root.eligible.iter().copied().collect()
    } else {
        vec![movement]
    };
    let mut unresolved = false;
    for candidate in candidates {
        match *root
            .legal
            .get(candidate)
            .ok_or_else(|| io::Error::other(format!("missing distance for {candidate}")))?
        {
            Distance::Mate(found)
                if found.signum() == plies.signum()
                    && found.unsigned_abs() <= plies.unsigned_abs() => {}
            Distance::NoneWithin(bound) if plies.unsigned_abs() > bound => unresolved = true,
            Distance::Mate(_) | Distance::Draw | Distance::NoneWithin(_) => return Ok(false),
        }
    }
    if unresolved {
        bounded_claim(root.name, place, movement, mate)
    } else {
        Ok(true)
    }
}

fn bounded_claim(root: &str, place: u8, movement: &str, mate: i16) -> io::Result<bool> {
    // Mate 128 is 255 plies. The helper accepts up to mate 127 and searches
    // at most 15 plies, so its verdict has the same bound for either claim.
    let helper_mate = mate.min(127);
    let output = Command::new("python3")
        .current_dir(repository_root())
        .args([
            "-I",
            "verification/expectations/fisher-wrmg/derive.py",
            "--claim",
            root,
            &place.to_string(),
            movement,
            &helper_mate.to_string(),
        ])
        .output()?;
    let line = String::from_utf8(output.stdout).map_err(io::Error::other)?;
    match (
        output.status.code(),
        line.split_once('\t').map(|(verdict, _)| verdict),
    ) {
        (Some(0), Some("true")) => Ok(true),
        (Some(4), Some("false")) => Ok(false),
        (Some(3), Some("indeterminate")) => Err(io::Error::other(format!(
            "{root} place {place} {movement} mate {mate}: {}",
            line.trim_end()
        ))),
        _ => Err(io::Error::other(format!(
            "{root} place {place} {movement} mate {mate}: bounded helper failed ({}): {} {}",
            output.status,
            line.trim_end(),
            String::from_utf8_lossy(&output.stderr).trim_end()
        ))),
    }
}

fn check_claims(beyond_table: bool) -> io::Result<()> {
    let roots = staged_places()?;
    let mut failures = Vec::new();
    for case in cases(CLAIMS) {
        let root = root_named(&roots, case.field("root"))?;
        let place = case.field("place").parse().map_err(io::Error::other)?;
        let claim = case.field("claim");
        let movement = case.field("root_move");
        if (case.field("decided_by") == "derive.py --claim") != beyond_table {
            continue;
        }
        assert!(
            root.legal.contains_key(movement),
            "{}: illegal staged move {movement}",
            root.name
        );
        let actual = judge(root, place, movement, mate_number(claim)?)?;
        if actual != (case.field("verdict") == "true") {
            failures.push(format!(
                "{} place {place} {movement} {claim}: {actual}, expected {}",
                root.name,
                case.field("verdict")
            ));
        }
    }
    finish(&failures)
}

#[test]
fn reported_mates_agree_with_the_staged_adjudications() -> io::Result<()> {
    check_claims(false)
}

#[test]
#[ignore = "the bounded Python claim helper can take minutes; see the staged activation instructions"]
fn reported_mates_beyond_the_table_use_the_bounded_helper() -> io::Result<()> {
    check_claims(true)
}

fn check_line(root: &Root, pv: &str, mate: Option<i16>) -> io::Result<()> {
    let mut board = root.position.chess.clone();
    let mut earlier = root.position.earlier.clone();
    let root_index = earlier.len();
    let length = pv.split_whitespace().count();
    for (index, word) in pv.split_whitespace().enumerate() {
        let movement = reference_move(&board, word).ok_or_else(|| {
            io::Error::other(format!(
                "illegal variation move {word} at ply {}",
                index + 1
            ))
        })?;
        earlier.push(board.clone());
        board.play_unchecked(movement);
        if mate.is_some() {
            let mut through_move = earlier.clone();
            through_move.push(board.clone());
            if !board.is_checkmate()
                && (principal_variation::drawn_by_rule(&through_move)
                    || principal_variation::second_occurrence_after_root(&through_move, root_index))
            {
                return Err(io::Error::other(format!(
                    "mate variation draws at ply {}",
                    index + 1
                )));
            }
        }
    }
    if let Some(mate) = mate
        && (length != usize::from(mate_distance(mate)?.unsigned_abs()) || !board.is_checkmate())
    {
        return Err(io::Error::other(format!(
            "variation does not end in checkmate at mate {mate}: {pv}"
        )));
    }
    Ok(())
}

fn send(engine: &mut Engine, text: &str) -> io::Result<()> {
    engine.send(format!("{text}\n").as_bytes())
}

fn await_reply(engine: &mut Engine, wanted: &str) -> io::Result<()> {
    let deadline = Instant::now() + HANG_TIMEOUT;
    while let Some(line) = engine.read_reply(deadline)? {
        if line == wanted {
            return Ok(());
        }
    }
    Err(io::Error::other(format!("no {wanted}")))
}

#[derive(Clone, Copy, Debug)]
enum Form {
    Warmed,
    Cleared,
    Fresh,
}

fn play_session(
    case: &Case,
    roots: &BTreeMap<&str, Root>,
    selective: bool,
    form: Form,
) -> io::Result<Vec<String>> {
    let mut engine = Engine::start()?;
    send(&mut engine, "uci")?;
    await_reply(&mut engine, "uciok")?;
    send(
        &mut engine,
        &format!("setoption name SelectiveSearch value {selective}"),
    )?;
    send(&mut engine, "isready")?;
    await_reply(&mut engine, "readyok")?;
    let mut failures = Vec::new();
    if !matches!(form, Form::Fresh) {
        run_search(
            &mut engine,
            root_named(roots, case.field("earlier_root"))?,
            case.field("earlier_multipv"),
            case.field("earlier_position"),
            case.field("earlier_go"),
            "-",
            &mut failures,
        )?;
        if matches!(form, Form::Cleared) {
            send(&mut engine, "ucinewgame")?;
            send(&mut engine, "isready")?;
            await_reply(&mut engine, "readyok")?;
        }
    }
    assert_eq!(option(case.field("go"), "depth")?, case.field("depth"));
    run_search(
        &mut engine,
        root_named(roots, case.field("root"))?,
        case.field("multipv"),
        case.field("position"),
        case.field("go"),
        case.field("stop_before_depth"),
        &mut failures,
    )?;
    send(&mut engine, "quit")?;
    engine.wait_for_success(HANG_TIMEOUT)?;
    Ok(failures)
}

struct Place<'a> {
    depth: u8,
    number: u8,
    score: &'a str,
    root_move: &'a str,
    pv: &'a str,
}

fn interpret(line: &str) -> io::Result<Place<'_>> {
    let info =
        search_info(line).ok_or_else(|| io::Error::other(format!("invalid info: {line}")))?;
    if !score_matches(info.score) {
        return Err(io::Error::other(format!("invalid score: {}", info.score)));
    }
    checked_score(info.score)?;
    let full = info
        .full
        .ok_or_else(|| io::Error::other(format!("missing variation: {line}")))?;
    if full.tbhits.is_some_and(|hits| hits != "0") {
        return Err(io::Error::other(format!("unexpected Syzygy hits: {line}")));
    }
    Ok(Place {
        depth: info.depth.parse().map_err(io::Error::other)?,
        number: full.multipv,
        score: info.score,
        root_move: full
            .pv
            .split_whitespace()
            .next()
            .ok_or_else(|| io::Error::other("empty variation"))?,
        pv: full.pv,
    })
}

struct FinishedPlace {
    movement: String,
    score: String,
    proved: bool,
}

struct SearchReplies {
    reports: Vec<String>,
    movement: String,
    ponder: Option<String>,
}

fn read_search_replies(engine: &mut Engine, root: &str) -> io::Result<SearchReplies> {
    let deadline = Instant::now() + HANG_TIMEOUT;
    let mut reports = Vec::new();
    while let Some(line) = engine.read_reply(deadline)? {
        if let Some((movement, ponder)) = bestmove_words(&line) {
            return Ok(SearchReplies {
                reports,
                movement: movement.to_owned(),
                ponder: ponder.map(str::to_owned),
            });
        }
        if !line.starts_with("info depth ") {
            return Err(io::Error::other(format!(
                "{root}: unexpected search reply {line}"
            )));
        }
        reports.push(line);
    }
    Err(io::Error::other(format!("{root}: no bestmove")))
}

fn run_search(
    engine: &mut Engine,
    root: &Root,
    multipv: &str,
    command: &str,
    go: &str,
    stop: &str,
    failures: &mut Vec<String>,
) -> io::Result<()> {
    same_position(&root.position, &tracked(command)?)?;
    let eligible: BTreeSet<_> = go.split_once(" searchmoves ").map_or_else(
        || root.legal.keys().copied().collect(),
        |(_, moves)| moves.split_whitespace().collect(),
    );
    assert_eq!(eligible, root.eligible, "{}: searchmoves", root.name);
    let requested: u8 = option(go, "depth")?.parse().map_err(io::Error::other)?;
    let places: u8 = multipv.parse().map_err(io::Error::other)?;
    send(engine, &format!("setoption name MultiPV value {multipv}"))?;
    send(engine, command)?;
    send(engine, go)?;
    let SearchReplies {
        reports,
        movement,
        ponder,
    } = read_search_replies(engine, root.name)?;
    let mut finished = BTreeMap::new();
    let mut moves_by_depth = BTreeSet::new();
    for line in &reports {
        let place = interpret(line)?;
        let mate = place
            .score
            .starts_with("mate ")
            .then(|| mate_number(place.score))
            .transpose()?;
        if !(1..=requested).contains(&place.depth)
            || !(1..=places).contains(&place.number)
            || !eligible.contains(place.root_move)
        {
            return Err(io::Error::other(format!(
                "{}: unexpected depth, place or root move in {line}",
                root.name
            )));
        }
        if !moves_by_depth.insert((place.depth, place.root_move)) {
            return Err(io::Error::other(format!(
                "{}: root move {} repeated at depth {}",
                root.name, place.root_move, place.depth
            )));
        }
        let proved = check_report(root, &place, mate, failures)?;
        let previous = finished.insert(
            (place.depth, place.number),
            FinishedPlace {
                movement: place.root_move.to_owned(),
                score: place.score.to_owned(),
                proved,
            },
        );
        if previous.is_some() {
            return Err(io::Error::other(format!(
                "{}: duplicate depth and place in {line}",
                root.name
            )));
        }
    }
    let (&(depth, _), _) = finished
        .last_key_value()
        .ok_or_else(|| io::Error::other("no finished depths"))?;
    for n in 1..=depth {
        for p in 1..=places {
            if !finished.contains_key(&(n, p)) {
                return Err(io::Error::other(format!(
                    "{}: missing depth {n}, place {p}",
                    root.name
                )));
            }
        }
    }
    let first = finished
        .get(&(depth, 1))
        .ok_or_else(|| io::Error::other("missing first place"))?;
    if movement != first.movement {
        return Err(io::Error::other(format!(
            "{}: bestmove differs from the last first place",
            root.name
        )));
    }
    if let Some(ponder) = ponder {
        check_line(root, &format!("{movement} {ponder}"), None)?;
    }
    if depth < requested
        && !(stop.strip_prefix("only after ") == Some(first.score.as_str()) && first.proved)
    {
        failures.push(format!(
            "{}: early stop at depth {depth}/{requested} on {} (proved={})",
            root.name, first.score, first.proved
        ));
    }
    Ok(())
}

fn check_report(
    root: &Root,
    place: &Place<'_>,
    mate: Option<i16>,
    failures: &mut Vec<String>,
) -> io::Result<bool> {
    let label = format!(
        "{} depth {} place {} {} {}",
        root.name, place.depth, place.number, place.root_move, place.score
    );
    let line_ok = match check_line(root, place.pv, mate) {
        Ok(()) => true,
        Err(error) => {
            failures.push(format!("{label}: {error}"));
            false
        }
    };
    let proved = if let Some(mate) = mate {
        // A legal variation cannot establish a forced mate.
        judge(root, place.number, place.root_move, mate)?
    } else {
        false
    };
    if mate.is_some() && !proved {
        failures.push(format!("{label}: mate claim disproved"));
    }
    Ok(line_ok && proved)
}

fn finish(failures: &[String]) -> io::Result<()> {
    if failures.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other(failures.join("\n")))
    }
}

fn sessions(forms: &[Form]) -> io::Result<()> {
    let roots = staged_places()?;
    let mut failures = Vec::new();
    for case in cases(SESSIONS) {
        for selective in [false, true] {
            for &form in forms {
                let name = format!("{} {form:?} selective={selective}", case.field("name"));
                match play_session(&case, &roots, selective, form) {
                    Ok(findings) => failures.extend(
                        findings
                            .into_iter()
                            .map(|finding| format!("{name}: {finding}")),
                    ),
                    Err(error) => failures.push(format!("{name}: {error}")),
                }
            }
        }
    }
    finish(&failures)
}

#[test]
fn warmed_searches_only_report_proved_mates() -> io::Result<()> {
    sessions(&[Form::Warmed])
}

#[test]
fn cleared_and_fresh_searches_only_report_proved_mates() -> io::Result<()> {
    sessions(&[Form::Cleared, Form::Fresh])
}
