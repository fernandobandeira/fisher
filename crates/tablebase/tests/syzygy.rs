mod support;

use std::{
    collections::BTreeSet,
    env,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
};

use rules::Position;
use tablebase::{Tablebase, Wdl};

use support::{TestResult, with_probe_timeout};

const TABLES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy"
);
const BROKEN_FEN: &str = "8/8/8/1n1R4/8/5K1k/8/8 b - - 0 1";

const PUBLISHED_SMALL: &str =
    include_str!("../../../verification/expectations/syzygy/published-3-4.tsv");
const RANDOM_THREE: &str = include_str!("../../../verification/expectations/syzygy/random-3.tsv");
const RANDOM_FOUR: &str = include_str!("../../../verification/expectations/syzygy/random-4.tsv");
const PUBLISHED_FIVE: &str =
    include_str!("../../../verification/expectations/syzygy/published-5.tsv");
const RANDOM_FIVE: &str = include_str!("../../../verification/expectations/syzygy/random-5.tsv");
const PUBLISHED_LARGE: &str =
    include_str!("../../../verification/expectations/syzygy/published-6-7.tsv");
const BROKEN: &str = include_str!("../../../verification/expectations/syzygy/broken.tsv");

struct Fixture<'header, 'data> {
    header: &'header [&'data str],
    line: &'data str,
}

impl<'data> Fixture<'_, 'data> {
    fn get(&self, name: &str) -> Result<&'data str, String> {
        self.header
            .iter()
            .position(|&field| field == name)
            .and_then(|index| self.line.split('\t').nth(index))
            .ok_or_else(|| format!("missing {name} in fixture {}", self.line))
    }
}

fn check_fixtures<'data>(
    data: &'data str,
    mut check: impl FnMut(Fixture<'_, 'data>) -> TestResult,
) -> TestResult {
    let mut lines = data
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty());
    let header: Vec<_> = lines.next().ok_or("missing header")?.split('\t').collect();
    for line in lines {
        check(Fixture {
            header: &header,
            line,
        })?;
    }
    Ok(())
}

fn check_probes(tables: &Tablebase, data: &str, fallback: bool) -> TestResult {
    let mut checked = 0;
    check_fixtures(data, |fixture| {
        let mode = fixture.get("dtz-probe")?;
        if (mode == "one-ply") != fallback {
            return Ok(());
        }
        check_probe(tables, &fixture)?;
        checked += 1;
        Ok(())
    })?;
    assert!(checked > 0, "no rows selected for fallback={fallback}");
    Ok(())
}

fn check_probe(tables: &Tablebase, fixture: &Fixture<'_, '_>) -> TestResult {
    let id = fixture.get("id")?;
    let fen = fixture.get("fen")?;
    let position = Position::from_fen(fen)?;
    let wdl = match fixture.get("wdl")? {
        "-2" => Wdl::Loss,
        "-1" => Wdl::BlessedLoss,
        "0" => Wdl::Draw,
        "1" => Wdl::CursedWin,
        "2" => Wdl::Win,
        value => return Err(format!("unknown staged WDL {value}").into()),
    };
    let mode = fixture.get("dtz-probe")?;
    let dtz = fixture.get("dtz")?.parse()?;
    assert_eq!(
        tables
            .probe_wdl(&position)
            .map_err(|error| format!("{id} WDL, {fen}: {error}"))?,
        Some(wdl),
        "{id}, {fen}"
    );
    assert_eq!(
        tables
            .probe_dtz(&position)
            .map_err(|error| format!("{id} DTZ, {fen}: {error}"))?,
        Some(dtz),
        "{id} via {mode}, {fen}"
    );
    Ok(())
}

#[test]
fn staged_three_and_four_piece_results() -> TestResult {
    with_probe_timeout(|| {
        let tables = Tablebase::open(&[TABLES])?;
        for data in [PUBLISHED_SMALL, RANDOM_THREE, RANDOM_FOUR] {
            check_probes(&tables, data, false)?;
        }
        Ok(())
    })
}

#[test]
fn staged_one_ply_dtz_fallback() -> TestResult {
    with_probe_timeout(|| {
        let tables = Tablebase::open(&[TABLES])?;
        for data in [PUBLISHED_SMALL, RANDOM_THREE, RANDOM_FOUR] {
            check_probes(&tables, data, true)?;
        }
        Ok(())
    })
}

#[test]
#[ignore = "requires the tables downloaded by scripts/maintenance/fetch-syzygy"]
fn staged_five_six_and_seven_piece_results() -> TestResult {
    let download = env::var_os("FISHER_SYZYGY_DOWNLOAD")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("RUNNER_TEMP").map(|path| PathBuf::from(path).join("syzygy-download"))
        })
        .ok_or("set FISHER_SYZYGY_DOWNLOAD to the directory filled by scripts/maintenance/fetch-syzygy")?;
    let tables = Arc::new(Tablebase::open(&[Path::new(TABLES), &download])?);
    for data in [PUBLISHED_FIVE, RANDOM_FIVE, PUBLISHED_LARGE] {
        for fallback in [false, true] {
            // Give each pass its own hang timeout even when the runner is busy.
            let tables = Arc::clone(&tables);
            with_probe_timeout(move || check_probes(&tables, data, fallback))?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires the KNNvKP tables downloaded by scripts/maintenance/fetch-syzygy"]
fn staged_cursed_wins_and_blessed_losses() -> TestResult {
    with_probe_timeout(|| {
        let download = env::var_os("FISHER_SYZYGY_DOWNLOAD")
            .ok_or("set FISHER_SYZYGY_DOWNLOAD to the directory holding the KNNvKP pair")?;
        let tables = Tablebase::open(&[Path::new(TABLES), Path::new(&download)])?;
        let (mut wins, mut losses) = (0, 0);
        check_fixtures(RANDOM_FIVE, |fixture| {
            match fixture.get("kind")? {
                // random-5.tsv stages both of these groups from KNNvKP.
                "cursed-win" => wins += 1,
                "blessed-loss" => losses += 1,
                _ => return Ok(()),
            }
            check_probe(&tables, &fixture)
        })?;
        assert_eq!((wins, losses), (25, 25));
        Ok(())
    })
}

#[test]
fn structural_errors_in_staged_tables() -> TestResult {
    with_probe_timeout(|| {
        let position = Position::from_fen(BROKEN_FEN)?;
        let mut checked = BTreeSet::new();
        let mut exceptions = BTreeSet::new();
        check_fixtures(BROKEN, |fixture| {
            let case = fixture.get("case")?;
            let probe = fixture.get("probe")?;
            let required = fixture.get("required")?;
            if required == "not detected (D135)" {
                assert!(exceptions.insert((case, probe)));
                return Ok(());
            }
            let broken = Path::new(TABLES).join("broken").join(case);
            let tables = Tablebase::open(&[broken])?;
            match (probe, required) {
                ("wdl", "error") => assert_table_error(
                    tables.probe_wdl(&position),
                    case,
                    probe,
                    fixture.get("file")?,
                )?,
                ("dtz", "error") => assert_table_error(
                    tables.probe_dtz(&position),
                    case,
                    probe,
                    fixture.get("file")?,
                )?,
                ("wdl", "-2 or error") => {
                    let actual = tables.probe_wdl(&position);
                    assert!(
                        actual.is_err() || actual.is_ok_and(|wdl| wdl == Some(Wdl::Loss)),
                        "{case} {probe}"
                    );
                }
                ("wdl", "-2") => assert_eq!(
                    tables.probe_wdl(&position)?,
                    Some(Wdl::Loss),
                    "{case} {probe}"
                ),
                _ => return Err(format!("unknown requirement {case} {probe} {required}").into()),
            }
            assert!(checked.insert((case, probe)));
            Ok(())
        })?;
        assert_eq!(
            checked,
            BTreeSet::from([
                ("wdl-truncated", "wdl"),
                ("wdl-truncated", "dtz"),
                ("wdl-bad-magic", "wdl"),
                ("wdl-bad-magic", "dtz"),
                ("dtz-truncated", "wdl"),
                ("dtz-truncated", "dtz"),
                ("dtz-bad-magic", "wdl"),
                ("dtz-bad-magic", "dtz"),
                ("dtz-flipped-byte", "wdl"),
            ])
        );
        assert_eq!(
            exceptions,
            BTreeSet::from([
                ("wdl-flipped-byte", "wdl"),
                ("wdl-flipped-byte", "dtz"),
                ("dtz-flipped-byte", "dtz"),
            ])
        );
        Ok(())
    })
}

fn assert_table_error<T>(
    actual: std::io::Result<Option<T>>,
    case: &str,
    probe: &str,
    file: &str,
) -> TestResult {
    let error = actual
        .err()
        .ok_or("structurally broken table returned a result")?;
    assert_eq!(
        error.kind(),
        ErrorKind::InvalidData,
        "{case} {probe}: {error}"
    );
    assert!(error.to_string().contains(file), "{case} {probe}: {error}");
    Ok(())
}

#[test]
fn catalog_reports_staged_tables() -> TestResult {
    fn send_and_sync<T: Send + Sync>() {}
    send_and_sync::<Tablebase>();
    let tables = Tablebase::open(&[TABLES])?;
    assert_eq!(
        (
            tables.wdl_count(),
            tables.dtz_count(),
            tables.largest_piece_count()
        ),
        (35, 35, 4)
    );

    let tables = Tablebase::open(&[Path::new(TABLES), &Path::new(TABLES).join("five pieces")])?;
    assert_eq!(
        (
            tables.wdl_count(),
            tables.dtz_count(),
            tables.largest_piece_count()
        ),
        (36, 36, 5)
    );
    Ok(())
}

#[test]
fn unavailable_directories() -> TestResult {
    let path = Path::new(TABLES);
    let empty = path.join("empty");
    let missing = path.join("missing");
    let Err(error) = Tablebase::open(&[path, &missing]) else {
        return Err("accepted a missing directory".into());
    };
    assert_eq!(
        error.to_string(),
        format!("SyzygyPath {} is not a directory", missing.display())
    );
    let Err(error) = Tablebase::open(&[empty.as_path()]) else {
        return Err("accepted an empty directory".into());
    };
    assert_eq!(
        error.to_string(),
        format!("SyzygyPath {} holds no table", empty.display())
    );

    Ok(())
}

#[test]
fn unsupported_positions() -> TestResult {
    let path = Path::new(TABLES);
    let tables = Tablebase::open(&[path])?;
    let castling = Position::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1")?;
    let five = Position::from_fen("4k3/8/8/8/8/8/4PPP1/4K3 w - - 0 1")?;
    for position in [&castling, &five] {
        assert_eq!(tables.probe_wdl(position)?, None);
        assert_eq!(tables.probe_dtz(position)?, None);
    }
    Ok(())
}

#[test]
fn uncataloged_material_has_no_result() -> TestResult {
    let tables = Tablebase::open(&[Path::new(TABLES).join("broken/wdl-bad-magic")])?;
    let position = Position::from_fen("7k/8/8/8/8/8/4Q3/4K3 w - - 0 1")?;
    assert_eq!(tables.probe_wdl(&position)?, None);
    assert_eq!(tables.probe_dtz(&position)?, None);
    Ok(())
}

#[test]
fn wdl_is_ordered_for_the_side_to_move() {
    let outcomes = [
        Wdl::Loss,
        Wdl::BlessedLoss,
        Wdl::Draw,
        Wdl::CursedWin,
        Wdl::Win,
    ];
    assert!(outcomes.windows(2).all(|pair| pair.first() < pair.last()));
}
