use std::{
    fs::File,
    io::{self, ErrorKind, Result},
};

pub(super) fn invalid(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

pub(super) struct Reader<'a> {
    file: &'a File,
    // All ranges exclude the 16-byte checksum trailer.
    end: u64,
    offset: u64,
}

impl<'a> Reader<'a> {
    pub(super) fn new(file: &'a File) -> Result<Self> {
        let size = file.metadata()?.len();
        if size % 64 != 16 || size < 80 {
            return Err(invalid("has the wrong size"));
        }
        Ok(Self {
            file,
            end: size - 16,
            offset: 0,
        })
    }

    fn checked_end(&self, bytes: u64) -> Result<u64> {
        self.offset
            .checked_add(bytes)
            .filter(|&end| end <= self.end)
            .ok_or_else(|| invalid("has a layout outside the table"))
    }

    pub(super) fn check_remaining(&self, bytes: u64) -> Result<()> {
        self.checked_end(bytes).map(|_| ())
    }

    pub(super) fn skip(&mut self, bytes: u64) -> Result<u64> {
        let start = self.offset;
        self.offset = self.checked_end(bytes)?;
        Ok(start)
    }

    pub(super) fn align(&mut self, alignment: u64) -> Result<()> {
        let padding = (alignment - self.offset % alignment) % alignment;
        self.skip(padding)?;
        Ok(())
    }

    pub(super) fn finish(&mut self) -> Result<()> {
        self.align(64)?;
        if self.offset == self.end {
            Ok(())
        } else {
            Err(invalid("has the wrong size for its layout"))
        }
    }

    pub(super) fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let offset = self.skip(u64::try_from(N).map_err(io::Error::other)?)?;
        read_at(self.file, offset)
    }
}

pub(super) fn read_at<const N: usize>(file: &File, offset: u64) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    read_exact_at(file, &mut bytes, offset)?;
    Ok(bytes)
}

#[cfg(unix)]
pub(super) fn read_exact_at(file: &File, bytes: &mut [u8], offset: u64) -> Result<()> {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(bytes, offset)
}

#[cfg(windows)]
pub(super) fn read_exact_at(file: &File, bytes: &mut [u8], offset: u64) -> Result<()> {
    use std::os::windows::fs::FileExt;
    read_exact_with(bytes, offset, |bytes, offset| file.seek_read(bytes, offset))
}

#[cfg(any(windows, test))]
fn read_exact_with(
    mut bytes: &mut [u8],
    mut offset: u64,
    mut read: impl FnMut(&mut [u8], u64) -> Result<usize>,
) -> Result<()> {
    while !bytes.is_empty() {
        let count = retry_interrupted(|| read(bytes, offset))?;
        let count = std::num::NonZeroUsize::new(count).ok_or(ErrorKind::UnexpectedEof)?;
        bytes = bytes
            .get_mut(count.get()..)
            .ok_or_else(|| invalid("short positioned read"))?;
        offset += u64::try_from(count.get()).map_err(io::Error::other)?;
    }
    Ok(())
}

#[cfg(any(windows, test))]
fn retry_interrupted(mut read: impl FnMut() -> Result<usize>) -> Result<usize> {
    const MAX_RETRIES: usize = 16;
    for _ in 0..MAX_RETRIES {
        match read() {
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            result => return result,
        }
    }
    read()
}

mod tests;
