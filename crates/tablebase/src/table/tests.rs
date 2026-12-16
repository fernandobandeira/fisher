#![cfg(test)]

use std::{
    fs,
    io::ErrorKind,
    panic::resume_unwind,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

use rules::Position;

use super::{Board, Entry, Handles, Kind, Material};
use crate::{TEST_TIMEOUT, Tablebase, Wdl, pairs::BLOCK_BUFFER_REQUESTS, tests::TempDirectory};

const TABLES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy/"
);
const WDL: &[u8] = include_bytes!("../../../../verification/fixtures/syzygy/KRvKN.rtbw");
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
    let (arriving, arrived) = mpsc::channel();
    let (resume, resumed) = mpsc::channel();
    let resumed = Mutex::new(resumed);
    entry.before_first_open = Some(Box::new(move || {
        arriving.send(()).map_err(std::io::Error::other)?;
        resumed
            .lock()
            .map_err(crate::handles::lock_error)?
            .recv_timeout(TEST_TIMEOUT)
            .map_err(std::io::Error::other)
    }));
    let handles = Handles::with_limit(1);
    let position = Position::from_fen(POSITION)?;
    let board = Board::new(&position);
    thread::scope(|scope| {
        let probe = || entry.probe(&handles, &board, position.side_to_move(), Kind::Wdl, 0);
        let first = scope.spawn(probe);
        let second = scope.spawn(probe);
        for _ in 0..2 {
            arrived
                .recv_timeout(TEST_TIMEOUT)
                .map_err(std::io::Error::other)?;
        }
        for _ in 0..2 {
            resume.send(()).map_err(std::io::Error::other)?;
        }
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
    let folder = TempDirectory::new(name)?;
    check(folder.path())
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
        let waited = notification.recv_timeout(TEST_TIMEOUT);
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
fn dropping_a_discarded_lease_removes_the_handle() -> TestResult {
    let handles = Handles::with_limit(1);
    let table = entry("KRvK")?;
    let mut lease = handles.checkout(&table.path)?;
    lease.discard();
    drop(lease);
    let _next = handles.checkout(&table.path)?;
    assert_eq!(handles.opens.load(Ordering::Relaxed), 2);
    Ok(())
}

#[test]
fn warm_probe_finishes_while_another_file_is_opening() -> TestResult {
    let warm = entry("KRvKN")?;
    let cold = entry("KQvK")?;
    let mut handles = Handles::with_limit(2);
    let (opening, resume) = pause_open(&mut handles, &cold.path);
    let position = Position::from_fen(POSITION)?;
    let board = Board::new(&position);
    let probe = || warm.probe(&handles, &board, position.side_to_move(), Kind::Wdl, 0);
    assert_eq!(probe()?, Some(-2));

    thread::scope(|scope| {
        let cold = scope.spawn(|| cold.load(&handles, Kind::Wdl).map(drop));
        opening.recv_timeout(TEST_TIMEOUT)?;
        let (finished, result) = mpsc::channel();
        scope.spawn(move || drop(finished.send(probe())));
        let warm_result = result.recv_timeout(TEST_TIMEOUT);
        resume.send(())?;
        assert_eq!(warm_result??, Some(-2));
        cold.join()
            .map_err(|_| std::io::Error::other("cold open panicked"))??;
        Ok(())
    })
}

#[test]
fn an_open_in_flight_uses_capacity_and_failure_releases_it() -> TestResult {
    with_table_directory("reservation", |folder| {
        let mut handles = Handles::with_limit(1);
        let missing = folder.join("KQvK.rtbw");
        let (opening, resume) = pause_open(&mut handles, &missing);
        let (waiting, notification) = mpsc::channel();
        handles.waiting = Some(waiting);
        let other = entry("KRvK")?;

        thread::scope(|scope| {
            let failed = scope.spawn(|| handles.checkout(&missing).map(drop));
            opening.recv_timeout(TEST_TIMEOUT)?;
            let next = scope.spawn(|| other.load(&handles, Kind::Wdl).map(drop));
            let waited = notification.recv_timeout(TEST_TIMEOUT);
            resume.send(())?;
            waited?;
            let error = failed
                .join()
                .map_err(|_| std::io::Error::other("cold open panicked"))?
                .err()
                .ok_or("opened a missing file")?;
            assert_eq!(error.kind(), ErrorKind::NotFound);
            next.join()
                .map_err(|_| std::io::Error::other("waiting probe panicked"))??;
            Ok(())
        })
    })
}

#[test]
fn concurrent_checkouts_of_one_path_share_the_handle() -> TestResult {
    let table = entry("KRvK")?;
    let mut handles = Handles::with_limit(2);
    let (opening, resume) = pause_open(&mut handles, &table.path);
    let (waiting, notification) = mpsc::channel();
    handles.waiting = Some(waiting);
    let checkout = || handles.checkout(&table.path).map(drop);

    thread::scope(|scope| {
        let first = scope.spawn(checkout);
        opening.recv_timeout(TEST_TIMEOUT)?;
        let second = scope.spawn(checkout);
        let waited = notification.recv_timeout(TEST_TIMEOUT);
        // Release the opener before checking whether the waiter blocked.
        resume.send(())?;
        waited?;
        first
            .join()
            .map_err(|_| std::io::Error::other("first checkout panicked"))??;
        second
            .join()
            .map_err(|_| std::io::Error::other("second checkout panicked"))??;
        Ok::<_, Box<dyn std::error::Error>>(())
    })?;
    assert_eq!(handles.opens.load(Ordering::Relaxed), 1);
    Ok(())
}

#[test]
fn panicking_open_wakes_checkout_of_the_same_path() -> TestResult {
    let table = entry("KRvK")?;
    let mut handles = Handles::with_limit(1);
    let (opening, opened) = mpsc::channel();
    let (resume, resumed) = mpsc::channel();
    let (waiting, notification) = mpsc::channel();
    let first = AtomicBool::new(true);
    let resumed = Mutex::new(resumed);
    handles.waiting = Some(waiting);
    handles.before_open = Some(Box::new(move |_| {
        if first.swap(false, Ordering::Relaxed) {
            opening.send(()).map_err(std::io::Error::other)?;
            resumed
                .lock()
                .map_err(crate::handles::lock_error)?
                .recv_timeout(TEST_TIMEOUT * 3)
                .map_err(std::io::Error::other)?;
            resume_unwind(Box::new("panic in open hook"));
        }
        Ok(())
    }));
    let checkout = || handles.checkout(&table.path).map(drop);

    thread::scope(|scope| {
        let opener = scope.spawn(checkout);
        opened.recv_timeout(TEST_TIMEOUT)?;
        let waiter = scope.spawn(checkout);
        let waited = notification.recv_timeout(TEST_TIMEOUT);
        resume.send(())?;
        waited?;
        assert!(opener.join().is_err());
        waiter
            .join()
            .map_err(|_| std::io::Error::other("waiting checkout panicked"))??;
        Ok(())
    })
}

#[test]
fn checkout_reports_an_unavailable_cache_when_nobody_can_release_a_slot() -> TestResult {
    let mut handles = Handles::with_limit(0);
    let (waiting, notification) = mpsc::channel();
    handles.waiting = Some(waiting);
    drop(notification);
    let table = entry("KRvK")?;
    let error = handles
        .checkout(&table.path)
        .err()
        .ok_or("checked out a handle without capacity")?;
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    assert_eq!(error.to_string(), "has unavailable table cache state");
    Ok(())
}

fn pause_open(
    handles: &mut Handles,
    path: &std::path::Path,
) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (opening, notification) = mpsc::channel();
    let (resume, resumed) = mpsc::channel();
    let resumed = Mutex::new(resumed);
    let path = path.to_owned();
    handles.before_open = Some(Box::new(move |opening_path| {
        if opening_path == path {
            opening.send(()).map_err(std::io::Error::other)?;
            resumed
                .lock()
                .map_err(crate::handles::lock_error)?
                .recv_timeout(TEST_TIMEOUT * 3)
                .map_err(std::io::Error::other)?;
        }
        Ok(())
    }));
    (notification, resume)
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

#[test]
fn reserved_wdl_literal_is_rejected_before_capture_resolution() -> TestResult {
    with_table_directory("wdl-literal", |folder| {
        let path = folder.join("KQvK.rtbw");
        // Fathom uses literals 0 through 4 for the five WDL values.
        let mut bytes = vec![0x71, 0xe8, 0x23, 0x5d, 0x31, 0, 0x66, 0xee, 0x55, 0];
        bytes.extend([0x80, 5, 0x80, 0]);
        bytes.resize(80, 0);
        fs::write(&path, bytes)?;
        let entry = Entry::new(
            path,
            Material::from_name("KQvK").ok_or("invalid test material")?,
        );
        let position = Position::from_fen("7k/8/8/8/8/8/5Q2/K7 w - - 0 1")?;
        let error = entry
            .probe(
                &Handles::with_limit(1),
                &Board::new(&position),
                position.side_to_move(),
                Kind::Wdl,
                0,
            )
            .err()
            .ok_or("accepted a reserved WDL literal")?;
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert!(error.to_string().ends_with("has an invalid WDL value"));
        Ok(())
    })
}

#[test]
fn cursed_wdl_uses_the_third_and_fourth_dtz_maps_in_whole_moves() -> TestResult {
    with_table_directory("cursed-maps", |folder| {
        let path = folder.join("KRvKN.rtbz");
        // Fathom maps win, loss, cursed win, and blessed loss in that order.
        // At index one the last two maps store 7 and 11 whole moves in bytes,
        // or 263 and 267 in little-endian words.
        let bytes = [0, 0, 2, 4, 7, 2, 5, 11, 0x34, 0x12, 7, 1, 0x56, 0x34, 11, 1];
        fs::write(&path, bytes)?;
        let file = fs::File::open(path)?;
        let mut subtable = super::Subtable {
            encoding: crate::encoding::Encoding::new(
                Material::from_name("KRvKN").ok_or("invalid test material")?,
                0,
                0,
                15,
                vec![6, 14, 4, 10],
            )?,
            pairs: crate::pairs::Pairs::Constant(0),
            flags: 0x0e,
            maps: None,
        };
        for (wide, cursed, blessed, expected) in
            [(false, 3, 6, (14, 22)), (true, 8, 12, (526, 534))]
        {
            let map = |offset| super::Map {
                offset,
                length: 2,
                wide,
            };
            subtable.maps = Some([map(0), map(0), map(cursed), map(blessed)]);
            assert_eq!(
                (subtable.dtz(&file, 1, 1)?, subtable.dtz(&file, 1, -1)?),
                expected
            );
        }
        Ok(())
    })
}
