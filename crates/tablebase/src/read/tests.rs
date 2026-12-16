#![cfg(test)]

use std::io::{self, ErrorKind};

use super::read_exact_with;

#[test]
fn consecutive_interruptions_return_the_last_error() -> Result<(), Box<dyn std::error::Error>> {
    let mut attempts = 0;
    let mut bytes = [0; 1];
    let error = read_exact_with(&mut bytes, 0, |_, _| {
        attempts += 1;
        // A success after the retry budget keeps the broken copy finite too.
        if attempts == 18 {
            Ok(1)
        } else {
            Err(io::Error::new(ErrorKind::Interrupted, attempts.to_string()))
        }
    })
    .err()
    .ok_or("read retried past the allowed interruptions")?;
    assert_eq!(error.kind(), ErrorKind::Interrupted);
    assert_eq!(error.to_string(), "17");
    assert_eq!(attempts, 17);
    Ok(())
}

#[test]
fn progress_resets_the_interruption_budget() -> io::Result<()> {
    let mut attempts = 0;
    let mut bytes = [0; 2];
    read_exact_with(&mut bytes, 5, |remaining, offset| {
        attempts += 1;
        if attempts % 17 == 0 {
            let byte = remaining.first_mut().ok_or(ErrorKind::InvalidData)?;
            *byte = u8::try_from(offset).map_err(io::Error::other)?;
            Ok(1)
        } else {
            Err(ErrorKind::Interrupted.into())
        }
    })?;
    assert_eq!(bytes, [5, 6]);
    assert_eq!(attempts, 34);
    Ok(())
}

#[test]
fn eof_and_other_errors_end_the_read_immediately() {
    for (response, kind) in [
        (Ok(0), ErrorKind::UnexpectedEof),
        (Ok(2), ErrorKind::InvalidData),
        (
            Err(ErrorKind::PermissionDenied),
            ErrorKind::PermissionDenied,
        ),
    ] {
        let mut attempts = 0;
        let result = read_exact_with(&mut [0; 1], 0, |_, _| {
            attempts += 1;
            if attempts == 1 {
                response.map_err(io::Error::from)
            } else {
                Ok(1)
            }
        });
        assert_eq!(result.err().map(|error| error.kind()), Some(kind));
        assert_eq!(attempts, 1);
    }
}

#[test]
fn positioned_read_returns_the_stored_bytes_and_rejects_eof()
-> Result<(), Box<dyn std::error::Error>> {
    // KRvKN WDL magic, documented in the Fathom reader.
    let file = std::fs::File::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/fixtures/syzygy/KRvKN.rtbw"
    ))?;
    assert_eq!(super::read_at::<4>(&file, 0)?, [0x71, 0xe8, 0x23, 0x5d]);
    let error = super::read_at::<1>(&file, file.metadata()?.len())
        .err()
        .ok_or("read past the end of a table")?;
    assert_eq!(error.kind(), ErrorKind::UnexpectedEof);
    Ok(())
}
