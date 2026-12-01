#![cfg(test)]

use std::{
    fs,
    io::ErrorKind,
    sync::{Barrier, atomic::Ordering},
    thread,
};

use rules::Position;

use super::{Board, Entry, Handles, Kind, Material};
use crate::{Tablebase, Wdl, pairs::BLOCK_BUFFER_REQUESTS};

const TABLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-data/syzygy/");
const WDL: &[u8] = include_bytes!("../../../../test-data/syzygy/KRvKN.rtbw");
const POSITION: &str = "8/8/8/1n1R4/8/5K1k/8/8 b - - 0 1";

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn entry(name: &str) -> Result<Entry, Box<dyn std::error::Error>> {
    let path = std::path::Path::new(TABLES).join(format!("{name}.rtbw"));
    Ok(Entry::new(
        path,
        Material::from_name(name).ok_or("invalid test material")?,
    ))
}

#[test]
fn two_cold_probes_open_and_parse_once() -> TestResult {
    let mut entry = entry("KRvKN")?;
    entry.before_first_open = Some(Barrier::new(2));
    let handles = Handles::with_limit(1);
    let position = Position::from_fen(POSITION)?;
    let board = Board::new(&position);
    thread::scope(|scope| {
        let probe = || entry.probe(&handles, &board, position.side_to_move(), Kind::Wdl, 0);
        let first = scope.spawn(probe);
        let second = scope.spawn(probe);
        assert_eq!(
            first
                .join()
                .map_err(|_| std::io::Error::other("first probe panicked"))??,
            Some(-2)
        );
        assert_eq!(
            second
                .join()
                .map_err(|_| std::io::Error::other("second probe panicked"))??,
            Some(-2)
        );
        Ok::<_, std::io::Error>(())
    })?;
    assert_eq!(handles.opens.load(Ordering::Relaxed), 1);
    assert_eq!(entry.parses.load(Ordering::Relaxed), 1);
    Ok(())
}

#[test]
fn handles_close_in_recency_order_and_keep_parsed_metadata() -> TestResult {
    let handles = Handles::with_limit(2);
    let a = entry("KRvK")?;
    let b = entry("KQvK")?;
    let c = entry("KNvK")?;

    drop(a.load(&handles, Kind::Wdl)?);
    drop(b.load(&handles, Kind::Wdl)?);
    drop(a.load(&handles, Kind::Wdl)?);
    drop(c.load(&handles, Kind::Wdl)?);
    assert_eq!(handles.opens.load(Ordering::Relaxed), 3);

    let (_, active) = a.load(&handles, Kind::Wdl)?;
    drop(c.load(&handles, Kind::Wdl)?);
    assert_eq!(
        handles.opens.load(Ordering::Relaxed),
        3,
        "recent A survived eviction"
    );

    // A is now least recent but still leased. Reopening B must evict C.
    drop(b.load(&handles, Kind::Wdl)?);
    assert_eq!(handles.opens.load(Ordering::Relaxed), 4);
    assert_eq!(
        crate::read::read_at::<4>(&active.handle()?.file, 0)?,
        Kind::Wdl.magic()
    );
    drop(c.load(&handles, Kind::Wdl)?);
    assert_eq!(handles.opens.load(Ordering::Relaxed), 5);
    assert_eq!(b.parses.load(Ordering::Relaxed), 1);
    Ok(())
}

#[test]
fn rejected_block_never_requests_a_buffer() -> TestResult {
    with_table_directory("buffer", check_block_buffer)
}

#[test]
fn block_shift_above_the_scanned_maximum_is_rejected() -> TestResult {
    with_table_directory("shift", |folder| {
        let path = folder.join("KRvKN.rtbw");
        let position = Position::from_fen(POSITION)?;
        for (shift, reason) in [
            (10, "has compressed sections larger than the table"),
            (11, "has invalid compressed block geometry"),
        ] {
            let mut bytes = WDL.to_vec();
            *bytes.get_mut(11).ok_or("no shift in the test table")? = shift;
            fs::write(&path, bytes)?;
            let error = Tablebase::open(&[folder])?
                .probe_wdl(&position)
                .err()
                .ok_or("accepted oversized compressed blocks")?;
            assert_eq!(error.kind(), ErrorKind::InvalidData);
            assert!(error.to_string().ends_with(reason), "{error}");
        }
        Ok(())
    })
}

fn with_table_directory(
    name: &str,
    check: impl FnOnce(&std::path::Path) -> TestResult,
) -> TestResult {
    let folder = std::env::temp_dir().join(format!("fisher-table-{name}-{}", std::process::id()));
    fs::create_dir(&folder)?;
    let result = check(&folder);
    fs::remove_dir_all(folder)?;
    result
}

fn check_block_buffer(folder: &std::path::Path) -> TestResult {
    let path = folder.join("KRvKN.rtbw");
    let position = Position::from_fen(POSITION)?;
    fs::write(&path, WDL)?;
    BLOCK_BUFFER_REQUESTS.set(0);
    assert_eq!(
        Tablebase::open(&[folder])?.probe_wdl(&position)?,
        Some(Wdl::Loss)
    );
    assert!(BLOCK_BUFFER_REQUESTS.get() > 0);

    let mut bytes = WDL.to_vec();
    *bytes.get_mut(11).ok_or("no shift in the test table")? = 8;
    fs::write(&path, bytes)?;
    BLOCK_BUFFER_REQUESTS.set(0);
    let error = Tablebase::open(&[folder])?
        .probe_wdl(&position)
        .err()
        .ok_or("enlarged compressed blocks returned WDL")?;
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    assert!(
        error
            .to_string()
            .ends_with("has compressed sections larger than the table")
    );
    assert_eq!(BLOCK_BUFFER_REQUESTS.get(), 0);

    let staged = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/oversized-block"
    );
    let error = Tablebase::open(&[staged])?
        .probe_wdl(&position)
        .err()
        .ok_or("the staged oversized block returned WDL")?;
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    assert_eq!(BLOCK_BUFFER_REQUESTS.get(), 0);
    Ok(())
}

#[test]
fn checkout_waits_when_every_handle_is_leased() -> TestResult {
    let (waiting, notification) = std::sync::mpsc::channel();
    let mut handles = Handles::with_limit(1);
    handles.waiting = Some(waiting);
    let handles = &handles;
    let a = entry("KRvK")?;
    let b = entry("KQvK")?;
    let (_, lease) = a.load(handles, Kind::Wdl)?;
    thread::scope(|scope| {
        let next = scope.spawn(|| b.load(handles, Kind::Wdl));
        let waited = notification.recv_timeout(std::time::Duration::from_secs(5));
        drop(lease);
        waited?;
        let (_, next) = next
            .join()
            .map_err(|_| std::io::Error::other("waiting probe panicked"))??;
        assert_eq!(
            crate::read::read_at::<4>(&next.handle()?.file, 0)?,
            Kind::Wdl.magic()
        );
        Ok::<_, Box<dyn std::error::Error>>(())
    })?;
    assert_eq!(handles.opens.load(Ordering::Relaxed), 2);
    Ok(())
}

#[test]
fn reopening_a_handle_checks_the_file_behind_the_parsed_offsets() -> TestResult {
    with_table_directory("reopen", |folder| {
        let path = folder.join("KRvKN.rtbw");
        fs::write(&path, WDL)?;
        let a = Entry::new(
            path.clone(),
            Material::from_name("KRvKN").ok_or("invalid test material")?,
        );
        let b = entry("KRvK")?;
        let handles = Handles::with_limit(1);
        let position = Position::from_fen(POSITION)?;
        let board = Board::new(&position);
        let probe = || a.probe(&handles, &board, position.side_to_move(), Kind::Wdl, 0);
        assert_eq!(probe()?, Some(-2));
        drop(b.load(&handles, Kind::Wdl)?);

        fs::remove_file(&path)?;
        assert_eq!(
            probe().err().ok_or("reopened a removed file")?.kind(),
            ErrorKind::NotFound
        );
        fs::write(path, [0; 80])?;
        let error = probe()
            .err()
            .ok_or("reused offsets for a replacement file")?;
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert!(
            error
                .to_string()
                .ends_with("has changed since its first probe")
        );
        Ok(())
    })
}

#[test]
fn a_cached_block_truncated_before_read_does_not_request_a_buffer() -> TestResult {
    with_table_directory("truncate", |folder| {
        let path = folder.join("KRvKN.rtbw");
        fs::write(&path, WDL)?;
        let position = Position::from_fen(POSITION)?;
        let tables = Tablebase::open(&[folder])?;
        assert_eq!(tables.probe_wdl(&position)?, Some(Wdl::Loss));
        // This position reads the block beginning at byte 63232 (broken.tsv).
        fs::OpenOptions::new()
            .write(true)
            .open(path)?
            .set_len(63232)?;
        BLOCK_BUFFER_REQUESTS.set(0);
        let error = tables
            .probe_wdl(&position)
            .err()
            .ok_or("read a truncated block")?;
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert!(
            error
                .to_string()
                .ends_with("has an invalid compressed block index")
        );
        assert_eq!(BLOCK_BUFFER_REQUESTS.get(), 0);
        Ok(())
    })
}
