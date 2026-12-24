use std::{collections::BTreeSet, io, time::Instant};

use super::{
    Engine, HANG_TIMEOUT, TranscriptIo, bestmove_words, chess_from_fen, reference_move, search_info,
};
use shakmaty::{Chess, Position as _};

const CASES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/halfmove-clock-reuse/cases.tsv"
));

struct Case<'a> {
    name: &'a str,
    seed: &'a str,
    seed_go: &'a str,
    root: &'a str,
    root_go: &'a str,
    tables: bool,
    ranks: Vec<(&'a str, &'a str)>,
    best: &'a str,
}

fn cases() -> io::Result<Vec<Case<'static>>> {
    let mut lines = CASES.lines().filter(|line| !line.starts_with('#'));
    assert_eq!(
        lines.next(),
        Some(
            "name\tseed_fen\tseed_go\troot_fen\troot_go\tsyzygy\tdepth1\tdepth2_reported_order\tbestmove\tdiscovered_by"
        )
    );
    let mut names = BTreeSet::new();
    let cases = lines
        .map(|line| {
            let fields = line.split('\t').collect::<Vec<_>>();
            let [
                name,
                seed,
                seed_go,
                root,
                root_go,
                syzygy,
                _,
                ranked,
                best,
                _,
            ] = fields[..]
            else {
                return Err(io::Error::other(format!("invalid case fields: {line}")));
            };
            assert!(names.insert(name), "repeated case {name}");
            assert!(matches!(syzygy, "-" | "verification/fixtures/syzygy"));
            assert!(seed_go == "go depth 1" || seed_go.starts_with("go depth 2 searchmoves "));
            let listed = root_go
                .strip_prefix("go depth 2 searchmoves ")
                .ok_or_else(|| io::Error::other(format!("{name}: invalid root command")))?;
            let ranks = ranked
                .split(", ")
                .map(|item| item.split_once(' ').ok_or_else(|| io::Error::other(item)))
                .collect::<io::Result<Vec<_>>>()?;
            assert_eq!(ranks.first().map(|&(movement, _)| movement), Some(best));
            assert_eq!(
                ranks
                    .iter()
                    .map(|&(movement, _)| movement)
                    .collect::<BTreeSet<_>>(),
                listed.split_whitespace().collect()
            );
            assert_eq!(ranks.len(), listed.split_whitespace().count());
            Ok(Case {
                name,
                seed,
                seed_go,
                root,
                root_go,
                tables: syzygy != "-",
                ranks,
                best,
            })
        })
        .collect::<io::Result<Vec<_>>>()?;
    assert_eq!(cases.len(), 28);
    Ok(cases)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Form {
    Retained,
    RetainedRanked,
    Cleared,
    Fresh,
    FreshRanked,
}

fn go(engine: &mut Engine, fen: &str, command: &str) -> io::Result<Vec<String>> {
    engine.send(format!("position fen {fen}\n").as_bytes())?;
    engine.send(format!("{command}\n").as_bytes())?;
    let deadline = Instant::now() + HANG_TIMEOUT;
    let mut replies = Vec::new();
    while let Some(reply) = engine.read_reply(deadline)? {
        let finished = reply.split_ascii_whitespace().next() == Some("bestmove");
        replies.push(reply);
        if finished {
            return Ok(replies);
        }
    }
    Err(io::Error::other("fisher exited before bestmove"))
}

fn replay(root: &Chess, variation: &str) -> io::Result<()> {
    let mut position = root.clone();
    for word in variation.split(' ') {
        let movement = reference_move(&position, word)
            .ok_or_else(|| io::Error::other(format!("illegal move {word} in {variation}")))?;
        position.play_unchecked(movement);
    }
    Ok(())
}

fn judge(case: &Case<'_>, ranks: usize, replies: &[String]) -> io::Result<()> {
    let root = chess_from_fen(case.root)?;
    let (last, information) = replies
        .split_last()
        .ok_or_else(|| io::Error::other("missing bestmove"))?;
    let (best, ponder) = bestmove_words(last)
        .ok_or_else(|| io::Error::other(format!("invalid bestmove: {last}")))?;
    replay(
        &root,
        &ponder.map_or_else(|| best.to_owned(), |word| format!("{best} {word}")),
    )?;

    let mut previous_depth = 1;
    let mut observed = Vec::new();
    for line in information {
        let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
        if !fields.iter().any(|&word| matches!(word, "score" | "pv")) {
            continue;
        }
        let parsed = search_info(line)
            .filter(|info| info.valid(false))
            .ok_or_else(|| io::Error::other(format!("invalid searched info: {line}")))?;
        let depth = match parsed.depth {
            "1" => 1_u8,
            "2" => 2_u8,
            _ => return Err(io::Error::other(format!("unexpected depth: {line}"))),
        };
        let full = parsed.full.ok_or_else(|| io::Error::other(line.as_str()))?;
        if depth < previous_depth {
            return Err(io::Error::other(format!("unexpected depth order: {line}")));
        }
        previous_depth = depth;
        super::reported_score(parsed.score, depth)?;
        replay(&root, full.pv)?;
        if depth == 2 {
            if usize::from(full.multipv) != observed.len() + 1 {
                return Err(io::Error::other(format!("unexpected rank order: {line}")));
            }
            let first = full.pv.split(' ').next().unwrap_or_default();
            observed.push((first, parsed.score));
        }
    }
    if observed.len() != ranks {
        return Err(io::Error::other(format!(
            "expected {ranks} ranks at depth 2, found {}",
            observed.len()
        )));
    }
    let expected = case
        .ranks
        .get(..ranks)
        .ok_or_else(|| io::Error::other("case does not carry the requested ranks"))?;
    if observed != expected || best != case.best {
        return Err(io::Error::other(format!(
            "depth 2 {observed:?}, bestmove {best}; expected {:?}, bestmove {}",
            expected, case.best
        )));
    }
    Ok(())
}

fn session(case: &Case<'_>, form: Form) -> io::Result<()> {
    let mut engine = Engine::start_exact()?;
    if case.tables {
        engine.send(b"setoption name SyzygyPath value verification/fixtures/syzygy\n")?;
    }
    let ranks = if matches!(form, Form::RetainedRanked | Form::FreshRanked) {
        engine.send(format!("setoption name MultiPV value {}\n", case.ranks.len()).as_bytes())?;
        case.ranks.len()
    } else {
        1
    };
    engine.send(b"ucinewgame\n")?;
    if !matches!(form, Form::Fresh | Form::FreshRanked) {
        go(&mut engine, case.seed, case.seed_go)?;
    }
    if form == Form::Cleared {
        engine.send(b"ucinewgame\n")?;
    }
    let replies = go(&mut engine, case.root, case.root_go)?;
    engine.send(b"quit\n")?;
    engine.wait_for_success(HANG_TIMEOUT)?;
    if let Some(line) = engine.read_reply(Instant::now() + HANG_TIMEOUT)? {
        return Err(io::Error::other(format!(
            "unexpected reply after bestmove: {line}"
        )));
    }
    judge(case, ranks, &replies)
}

#[test]
fn staged_halfmove_clocks_report_each_exact_rank() -> io::Result<()> {
    let mut differences = Vec::new();
    let mut count = 0;
    for case in cases()? {
        for form in [
            Form::Retained,
            Form::RetainedRanked,
            Form::Cleared,
            Form::Fresh,
            Form::FreshRanked,
        ] {
            let context = format!("{} {form:?}", case.name);
            if let Err(error) = session(&case, form) {
                differences.push(format!("{context}: {error}"));
            }
            count += 1;
        }
    }
    assert_eq!(count, 140);
    assert!(
        differences.is_empty(),
        "{} differences:\n{}",
        differences.len(),
        differences.join("\n")
    );
    Ok(())
}
