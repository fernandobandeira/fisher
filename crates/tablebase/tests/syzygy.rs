use std::{
    env,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use rules::Position;
use tablebase::Tablebase;

const TABLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-data/syzygy");
const BROKEN_FEN: &str = "8/8/8/1n1R4/8/5K1k/8/8 b - - 0 1";

const PUBLISHED_SMALL: &str = include_str!("../../../expectations/syzygy/published-3-4.tsv");
const RANDOM_THREE: &str = include_str!("../../../expectations/syzygy/random-3.tsv");
const RANDOM_FOUR: &str = include_str!("../../../expectations/syzygy/random-4.tsv");
const PUBLISHED_FIVE: &str = include_str!("../../../expectations/syzygy/published-5.tsv");
const RANDOM_FIVE: &str = include_str!("../../../expectations/syzygy/random-5.tsv");
const PUBLISHED_LARGE: &str = include_str!("../../../expectations/syzygy/published-6-7.tsv");
const BROKEN: &str = include_str!("../../../expectations/syzygy/broken.tsv");

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Fixture<'a> {
    header: &'a [&'a str],
    line: &'a str,
}

impl<'a> Fixture<'a> {
    fn get(&self, name: &str) -> Result<&'a str, String> {
        self.header
            .iter()
            .position(|&field| field == name)
            .and_then(|index| self.line.split('\t').nth(index))
            .ok_or_else(|| format!("missing {name} in fixture {}", self.line))
    }
}

fn check_fixtures(data: &str, mut check: impl FnMut(Fixture<'_>) -> TestResult) -> TestResult {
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
        let id = fixture.get("id")?;
        let fen = fixture.get("fen")?;
        let position = Position::from_fen(fen)?;
        let (wdl, dtz) = (fixture.get("wdl")?.parse()?, fixture.get("dtz")?.parse()?);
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
        checked += 1;
        Ok(())
    })?;
    assert!(checked > 0, "no rows selected for fallback={fallback}");
    Ok(())
}

#[test]
fn staged_three_and_four_piece_results() -> TestResult {
    let tables = Tablebase::open(&[TABLES])?;
    for data in [PUBLISHED_SMALL, RANDOM_THREE, RANDOM_FOUR] {
        check_probes(&tables, data, false)?;
    }
    Ok(())
}

#[test]
fn staged_one_ply_dtz_fallback() -> TestResult {
    let tables = Tablebase::open(&[TABLES])?;
    for data in [PUBLISHED_SMALL, RANDOM_THREE, RANDOM_FOUR] {
        check_probes(&tables, data, true)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires the tables downloaded by scripts/fetch-syzygy"]
fn staged_five_six_and_seven_piece_results() -> TestResult {
    let download = env::var_os("FISHER_SYZYGY_DOWNLOAD")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("RUNNER_TEMP").map(|path| PathBuf::from(path).join("syzygy-download"))
        })
        .ok_or("set FISHER_SYZYGY_DOWNLOAD to the directory filled by scripts/fetch-syzygy")?;
    let tables = Tablebase::open(&[Path::new(TABLES), &download])?;
    for data in [PUBLISHED_FIVE, RANDOM_FIVE, PUBLISHED_LARGE] {
        check_probes(&tables, data, false)?;
        check_probes(&tables, data, true)?;
    }
    Ok(())
}

#[test]
fn structural_errors_in_staged_tables() -> TestResult {
    let position = Position::from_fen(BROKEN_FEN)?;
    check_fixtures(BROKEN, |fixture| {
        let case = fixture.get("case")?;
        let broken = Path::new(TABLES).join("broken").join(case);
        let tables = Tablebase::open(&[broken])?;
        let probe = fixture.get("probe")?;
        let required = fixture.get("required")?;
        if required == "not detected (D135)" {
            return Ok(());
        }
        let actual = match probe {
            "wdl" => tables.probe_wdl(&position),
            "dtz" => tables.probe_dtz(&position),
            _ => return Err(format!("unknown probe {probe}").into()),
        };
        match required {
            "error" => {
                let error = actual.expect_err("structurally broken table returned a result");
                assert_eq!(
                    error.kind(),
                    ErrorKind::InvalidData,
                    "{case} {probe}: {error}"
                );
                assert!(
                    error.to_string().contains(fixture.get("file")?),
                    "{case} {probe}: {error}"
                );
            }
            "-2 or error" => assert!(
                actual.is_err() || actual.is_ok_and(|wdl| wdl == Some(-2)),
                "{case} {probe}"
            ),
            "-2" => assert_eq!(actual?, Some(-2), "{case} {probe}"),
            value => return Err(format!("unknown requirement {value}").into()),
        }
        Ok(())
    })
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
fn missing_material_is_an_error() -> TestResult {
    let tables = Tablebase::open(&[Path::new(TABLES).join("broken/wdl-bad-magic")])?;
    let missing_material = Position::from_fen("7k/8/8/8/8/8/4Q3/4K3 w - - 0 1")?;
    for result in [
        tables.probe_wdl(&missing_material),
        tables.probe_dtz(&missing_material),
    ] {
        let error = result.expect_err("missing material returned a result");
        assert_eq!(error.kind(), ErrorKind::NotFound);
        assert_eq!(error.to_string(), "table for KQvK (rtbw) is missing");
    }
    Ok(())
}
