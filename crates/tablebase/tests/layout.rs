mod support;

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use rules::Position;
use tablebase::{Tablebase, Wdl};

use support::{TestResult, with_probe_timeout};

const WDL: &[u8] = include_bytes!("../../../verification/fixtures/syzygy/KRvKN.rtbw");
const POSITION: &str = "8/8/8/1n1R4/8/5K1k/8/8 b - - 0 1";

struct Folder(PathBuf);

impl Folder {
    fn new() -> std::io::Result<Self> {
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir();
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(std::io::Error::other)?
            .as_nanos();
        loop {
            let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!(
                "fisher-tablebase-{}-{started}-{sequence}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
    }

    fn with_probe_timeout(test: impl FnOnce(&Path) -> TestResult + Send + 'static) -> TestResult {
        // Keep the cleanup owner here even if the worker blocks in a probe.
        let folder = Self::new()?;
        let path = folder.0.clone();
        with_probe_timeout(move || test(&path))
    }

    fn open(&self) -> std::io::Result<Tablebase> {
        Tablebase::open(&[&self.0])
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

#[test]
fn opening_a_catalog_does_not_open_its_tables() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        let path = folder.join("KRvKN.rtbw");
        fs::write(&path, WDL)?;
        let tablebase = Tablebase::open(&[folder])?;
        fs::remove_file(&path)?;
        let position = Position::from_fen(POSITION)?;
        let error = tablebase
            .probe_wdl(&position)
            .err()
            .ok_or("removed table was still readable")?;
        assert_eq!(error.kind(), ErrorKind::NotFound);
        assert!(
            error.to_string().ends_with("KRvKN.rtbw is missing"),
            "{error}"
        );
        fs::write(path, WDL)?;
        assert_eq!(tablebase.probe_wdl(&position)?, Some(Wdl::Loss));
        assert_eq!(tablebase.probe_dtz(&position)?, None);
        Ok(())
    })
}

#[test]
fn malformed_layouts_with_valid_size_and_magic() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        let path = folder.join("KRvKN.rtbw");
        let position = Position::from_fen(POSITION)?;
        // Fathom's layout places the piece order here, then the first pairs header
        // at 10, followed by the code lengths and its first symbol at 50.
        for (offset, bytes, message) in [
            (
                4,
                &[0x51][..],
                "has table flags inconsistent with its material",
            ),
            (
                4,
                &[0x43][..],
                "has table flags inconsistent with its material",
            ),
            (
                4,
                &[0x40][..],
                "has table flags inconsistent with its material",
            ),
            (5, &[0xff][..], "has an invalid piece layout"),
            (6, &[0][..], "has an invalid piece layout"),
            (11, &[17][..], "has invalid compressed block geometry"),
            (12, &[0][..], "has invalid compressed block geometry"),
            (12, &[33][..], "has invalid compressed block geometry"),
            (14, &[0; 4][..], "has invalid compressed block geometry"),
            (19, &[0][..], "has invalid compressed pairs"),
            (18, &[65][..], "has invalid compressed pairs"),
            (48, &[0; 2][..], "has invalid compressed pairs"),
            (48, &[0, 16][..], "has invalid compressed pairs"),
            (50, &[0, 0, 0][..], "has a cycle in compressed pairs"),
            (50, &[0xff, 0x0f, 0][..], "has invalid compressed pairs"),
        ] {
            let mut table = WDL.to_vec();
            table
                .get_mut(offset..offset + bytes.len())
                .ok_or("fixture patch past table")?
                .copy_from_slice(bytes);
            check_invalid(folder, &path, &position, &table, message)?;
        }
        check_invalid(folder, &path, &position, &[0; 16], "has the wrong size")?;
        let shorter = WDL.get(..WDL.len() - 64).ok_or("table under one block")?;
        check_invalid(
            folder,
            &path,
            &position,
            shorter,
            "has a layout outside the table",
        )?;
        let mut longer = WDL.to_vec();
        longer.extend([0; 64]);
        check_invalid(
            folder,
            &path,
            &position,
            &longer,
            "has the wrong size for its layout",
        )?;
        Ok(())
    })
}

fn check_invalid(
    folder: &Path,
    path: &Path,
    position: &Position,
    bytes: &[u8],
    message: &str,
) -> std::io::Result<()> {
    fs::write(path, bytes)?;
    let tables = Tablebase::open(&[folder])?;
    let error = tables.probe_wdl(position).err().ok_or_else(|| {
        std::io::Error::other(format!("malformed layout returned WDL, expected {message}"))
    })?;
    assert_eq!(error.kind(), ErrorKind::InvalidData, "{error}");
    assert_eq!(error.to_string(), format!("{} {message}", path.display()));
    Ok(())
}

#[test]
fn mapped_dtz_values_use_the_loss_map_and_its_units() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        fs::write(folder.join("KRvKN.rtbw"), WDL)?;
        let path = folder.join("KRvKN.rtbz");
        let position = Position::from_fen(POSITION)?;
        // Fathom's DTZ layout allows four maps in either byte or little-endian
        // word units. The constant pairs header points to entry zero in the
        // map. A loss reads the second map. Dtz is -(1 + 9) in plies, or
        // -(1 + 2 * 9) when the map stores whole moves.
        for (wide, half_moves, expected) in [(false, true, -10), (true, false, -19)] {
            let mut bytes = vec![0xd7, 0x66, 0x0c, 0xa5, 0x41, 1, 14, 10, 6, 4];
            let flags = 0x83 + if wide { 0x10 } else { 0 } + if half_moves { 8 } else { 0 };
            bytes.extend([flags, 0]);
            for distance in [3u8, 9, 7, 11] {
                if wide {
                    bytes.extend([1, 0, distance, 0]);
                } else {
                    bytes.extend([1, distance]);
                }
            }
            bytes.resize(80, 0);
            fs::write(&path, bytes)?;
            assert_eq!(
                Tablebase::open(&[folder])?.probe_dtz(&position)?,
                Some(expected)
            );
        }
        Ok(())
    })
}

#[test]
fn catalog_ignores_other_entries_and_uses_the_first_directory() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        for name in [
            "KvK.rtbw",
            "KKRvK.rtbw",
            "KRvKPPPPP.rtbz",
            "KRvKX.rtbw",
            "KRvKN.rtbx",
        ] {
            fs::write(folder.join(name), [])?;
        }
        fs::create_dir(folder.join("KQvK.rtbw"))?;
        fs::write(folder.join("KRvKN.rtbw"), WDL)?;
        let broken = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../verification/fixtures/syzygy/broken/wdl-bad-magic");
        let tables = Tablebase::open(&[folder, folder, &broken])?;
        assert_eq!(
            (
                tables.wdl_count(),
                tables.dtz_count(),
                tables.largest_piece_count()
            ),
            (1, 1, 4)
        );
        assert_eq!(
            tables.probe_wdl(&Position::from_fen(POSITION)?)?,
            Some(Wdl::Loss)
        );
        Ok(())
    })
}

#[test]
fn king_pair_encoding_requires_kings_first() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        let path = folder.join("KNNvK.rtbw");
        let position = Position::from_fen("5k1N/8/8/8/8/8/8/N1K5 w - - 0 1")?;
        // Two constant WDL subtables, each describing a draw. Both encodings
        // list two knights and two kings, but only the first lists kings first.
        for (pieces, valid) in [
            ([0x66, 0xee, 0x22, 0x22], true),
            ([0x22, 0x22, 0x66, 0xee], false),
        ] {
            let mut bytes = vec![0x71, 0xe8, 0x23, 0x5d, 0x41, 0];
            bytes.extend(pieces);
            bytes.extend([0x80, 2, 0x80, 2]);
            bytes.resize(80, 0);
            if valid {
                fs::write(&path, bytes)?;
                assert_eq!(
                    Tablebase::open(&[folder])?.probe_wdl(&position)?,
                    Some(Wdl::Draw)
                );
            } else {
                check_invalid(
                    folder,
                    &path,
                    &position,
                    &bytes,
                    "has an invalid piece layout",
                )?;
            }
        }
        Ok(())
    })
}

#[test]
fn catalog_counts_only_dtz_with_wdl() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        let dtz = include_bytes!("../../../verification/fixtures/syzygy/KRvKN.rtbz");
        fs::write(folder.join("KQQQQQvK.rtbz"), dtz)?;
        let Err(error) = Tablebase::open(&[folder]) else {
            return Err("opened a catalog with no WDL files".into());
        };
        assert_eq!(error.kind(), ErrorKind::NotFound);
        // Fathom constant pairs encode a draw. This six-piece fixture exercises
        // discovery and a draw from WDL without downloading a real six-piece table.
        let mut wdl = [0; 80];
        wdl.get_mut(..16)
            .ok_or("short WDL fixture")?
            .copy_from_slice(&[
                0x71, 0xe8, 0x23, 0x5d, 0x61, 0, 0x66, 0xee, 0x22, 0x22, 0x22, 0x22, 0x80, 2, 0x80,
                2,
            ]);
        fs::write(folder.join("KNNNNvK.rtbw"), wdl)?;
        let tables = Tablebase::open(&[folder])?;
        assert_eq!(
            (
                tables.wdl_count(),
                tables.dtz_count(),
                tables.largest_piece_count()
            ),
            (1, 0, 6)
        );
        let position = Position::from_fen("7k/8/8/8/8/8/NNNN4/K7 b - - 0 1")?;
        assert_eq!(tables.probe_wdl(&position)?, Some(Wdl::Draw));
        assert_eq!(tables.probe_dtz(&position)?, Some(0));
        Ok(())
    })
}

#[test]
fn a_removed_dtz_file_is_an_error() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        fs::write(folder.join("KRvKN.rtbw"), WDL)?;
        let path = folder.join("KRvKN.rtbz");
        fs::write(
            &path,
            include_bytes!("../../../verification/fixtures/syzygy/KRvKN.rtbz"),
        )?;
        let tables = Tablebase::open(&[folder])?;
        fs::remove_file(&path)?;
        let error = tables
            .probe_dtz(&Position::from_fen(POSITION)?)
            .err()
            .ok_or("a cataloged DTZ file disappeared")?;
        assert_eq!(error.kind(), ErrorKind::NotFound);
        assert_eq!(error.to_string(), format!("{} is missing", path.display()));
        Ok(())
    })
}

#[cfg(unix)]
#[test]
fn an_unreadable_cataloged_file_is_an_error() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        let path = folder.join("KRvKN.rtbw");
        fs::write(&path, WDL)?;
        let tables = Tablebase::open(&[folder])?;
        fs::remove_file(&path)?;
        // A link loop makes open fail even when tests run with elevated permissions.
        std::os::unix::fs::symlink("KRvKN.rtbw", &path)?;
        let error = tables
            .probe_wdl(&Position::from_fen(POSITION)?)
            .err()
            .ok_or("an unreadable WDL file returned a result")?;
        assert!(
            error
                .to_string()
                .starts_with(&format!("{} could not be read", path.display()))
        );
        Ok(())
    })
}

#[cfg(unix)]
#[test]
fn catalog_errors_name_the_broken_symlink() -> Result<(), Box<dyn std::error::Error>> {
    let folder = Folder::new()?;
    let path = folder.0.join("KRvK.rtbw");
    std::os::unix::fs::symlink("missing", &path)?;
    let Err(error) = folder.open() else {
        return Err("accepted a broken table symlink".into());
    };
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert!(
        error.to_string().contains(&*path.to_string_lossy()),
        "{error}"
    );
    Ok(())
}

#[test]
fn a_failed_parse_can_retry_with_a_replacement_file() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        let path = folder.join("KRvKN.rtbw");
        let broken =
            include_bytes!("../../../verification/fixtures/syzygy/broken/wdl-bad-magic/KRvKN.rtbw");
        fs::write(&path, broken)?;
        let tables = Tablebase::open(&[folder])?;
        let position = Position::from_fen(POSITION)?;
        assert_eq!(
            tables
                .probe_wdl(&position)
                .err()
                .ok_or("bad magic was accepted")?
                .kind(),
            ErrorKind::InvalidData
        );
        fs::remove_file(&path)?;
        fs::write(&path, WDL)?;
        assert_eq!(tables.probe_wdl(&position)?, Some(Wdl::Loss));
        Ok(())
    })
}

#[test]
fn a_capture_requiring_uncataloged_material_has_no_result() -> Result<(), Box<dyn std::error::Error>>
{
    let folder = Folder::new()?;
    fs::write(folder.0.join("KRvKN.rtbw"), WDL)?;
    fs::write(
        folder.0.join("KRvKN.rtbz"),
        include_bytes!("../../../verification/fixtures/syzygy/KRvKN.rtbz"),
    )?;
    let tables = folder.open()?;
    // Black can capture the rook on d5, which requires the absent KNvK WDL.
    let position = Position::from_fen("8/8/8/3R4/8/4nK1k/8/8 b - - 0 1")?;
    assert_eq!(tables.probe_wdl(&position)?, None);
    assert_eq!(tables.probe_dtz(&position)?, None);
    Ok(())
}

#[test]
fn wdl_only_answers_dtz_when_the_result_needs_no_dtz_file() -> TestResult {
    Folder::with_probe_timeout(|folder| {
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/fixtures/syzygy");
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            if entry.path().extension().is_some_and(|ext| ext == "rtbw") {
                fs::copy(entry.path(), folder.join(entry.file_name()))?;
            }
        }
        let tables = Tablebase::open(&[folder])?;
        // python-chess 1.11.2 get_dtz with only the committed WDL files.
        for (fen, expected) in [
            ("4k3/7Q/8/8/8/8/2K5/7r b - - 1 1", Some(1)), // h1h7
            ("8/8/2p5/8/8/8/k7/4K3 b - - 0 1", Some(1)),  // c6c5
            ("8/7k/8/4P3/8/8/8/2K5 w - - 0 1", Some(0)),
            (POSITION, None),
        ] {
            assert_eq!(
                tables.probe_dtz(&Position::from_fen(fen)?)?,
                expected,
                "{fen}"
            );
        }
        Ok(())
    })
}
