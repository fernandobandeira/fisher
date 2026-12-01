use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use rules::Position;
use tablebase::Tablebase;

const WDL: &[u8] = include_bytes!("../../../test-data/syzygy/KRvKN.rtbw");
const POSITION: &str = "8/8/8/1n1R4/8/5K1k/8/8 b - - 0 1";

struct Folder(PathBuf);

impl Folder {
    fn new() -> std::io::Result<Self> {
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "fisher-tablebase-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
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
fn opening_a_catalog_does_not_open_its_tables() -> Result<(), Box<dyn std::error::Error>> {
    let folder = Folder::new()?;
    let path = folder.0.join("KRvKN.rtbw");
    fs::write(&path, WDL)?;
    let tablebase = folder.open()?;
    fs::remove_file(&path)?;
    let position = Position::from_fen(POSITION)?;
    let error = tablebase
        .probe_wdl(&position)
        .expect_err("removed table was still readable");
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert!(
        error.to_string().ends_with("KRvKN.rtbw is missing"),
        "{error}"
    );
    fs::write(path, WDL)?;
    assert_eq!(tablebase.probe_wdl(&position)?, Some(-2));
    assert_eq!(
        tablebase
            .probe_dtz(&position)
            .expect_err("absent DTZ table was read")
            .kind(),
        ErrorKind::NotFound
    );
    Ok(())
}

#[test]
fn malformed_layouts_with_valid_size_and_magic() -> Result<(), Box<dyn std::error::Error>> {
    let folder = Folder::new()?;
    let path = folder.0.join("KRvKN.rtbw");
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
        (50, &[0, 0, 0][..], "has invalid compressed pairs"),
        (50, &[0xff, 0x0f, 0][..], "has invalid compressed pairs"),
    ] {
        let mut table = WDL.to_vec();
        table
            .get_mut(offset..offset + bytes.len())
            .ok_or("fixture patch past table")?
            .copy_from_slice(bytes);
        check_invalid(&folder, &path, &position, &table, message)?;
    }
    check_invalid(&folder, &path, &position, &[0; 16], "has the wrong size")?;
    let shorter = WDL.get(..WDL.len() - 64).ok_or("table under one block")?;
    check_invalid(
        &folder,
        &path,
        &position,
        shorter,
        "has a layout outside the table",
    )?;
    let mut longer = WDL.to_vec();
    longer.extend([0; 64]);
    check_invalid(
        &folder,
        &path,
        &position,
        &longer,
        "has the wrong size for its layout",
    )?;
    Ok(())
}

#[test]
fn block_larger_than_its_file_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/oversized-block");
    let tables = Tablebase::open(&[directory])?;
    let position = Position::from_fen(POSITION)?;
    let error = tables
        .probe_wdl(&position)
        .expect_err("a header that describes more than the file holds returned WDL");
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    assert!(
        error
            .to_string()
            .ends_with("has compressed sections larger than the table")
    );
    Ok(())
}

fn check_invalid(
    folder: &Folder,
    path: &Path,
    position: &Position,
    bytes: &[u8],
    message: &str,
) -> std::io::Result<()> {
    fs::write(path, bytes)?;
    let tables = folder.open()?;
    let error = tables.probe_wdl(position).err().ok_or_else(|| {
        std::io::Error::other(format!("malformed layout returned WDL, expected {message}"))
    })?;
    assert_eq!(error.kind(), ErrorKind::InvalidData, "{error}");
    assert_eq!(error.to_string(), format!("{} {message}", path.display()));
    Ok(())
}

#[test]
fn mapped_dtz_values_use_the_loss_map_and_its_units() -> Result<(), Box<dyn std::error::Error>> {
    let folder = Folder::new()?;
    fs::write(folder.0.join("KRvKN.rtbw"), WDL)?;
    let path = folder.0.join("KRvKN.rtbz");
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
        assert_eq!(folder.open()?.probe_dtz(&position)?, Some(expected));
    }
    Ok(())
}

#[test]
fn catalog_ignores_other_entries_and_uses_the_first_directory()
-> Result<(), Box<dyn std::error::Error>> {
    let folder = Folder::new()?;
    for name in [
        "KvK.rtbw",
        "KKRvK.rtbw",
        "KRvKPPPPP.rtbz",
        "KRvKX.rtbw",
        "KRvKN.rtbx",
    ] {
        fs::write(folder.0.join(name), [])?;
    }
    fs::create_dir(folder.0.join("KQvK.rtbw"))?;
    fs::write(folder.0.join("KRvKN.rtbw"), WDL)?;
    let broken =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data/syzygy/broken/wdl-bad-magic");
    let tables = Tablebase::open(&[&folder.0, &folder.0, &broken])?;
    assert_eq!(
        (
            tables.wdl_count(),
            tables.dtz_count(),
            tables.largest_piece_count()
        ),
        (1, 1, 4)
    );
    assert_eq!(tables.probe_wdl(&Position::from_fen(POSITION)?)?, Some(-2));
    Ok(())
}

#[test]
fn king_pair_encoding_requires_kings_first() -> Result<(), Box<dyn std::error::Error>> {
    let folder = Folder::new()?;
    let path = folder.0.join("KNNvK.rtbw");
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
            assert_eq!(folder.open()?.probe_wdl(&position)?, Some(0));
        } else {
            check_invalid(
                &folder,
                &path,
                &position,
                &bytes,
                "has an invalid piece layout",
            )?;
        }
    }
    Ok(())
}
