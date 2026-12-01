use std::{
    collections::VecDeque,
    fs::{File, Metadata},
    io::{self, Result},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    time::SystemTime,
};

use crate::read::invalid;

const MAX_OPEN_FILES: usize = 128;

// A slot without a handle reserves capacity while its file is opening.
type Slots = VecDeque<(PathBuf, Option<Arc<OpenFile>>)>;

#[cfg(test)]
type OpenGate = Box<dyn Fn(&Path) -> Result<()> + Send + Sync>;

// Access to the cache ends at checkout. Positioned reads use a leased handle
// without holding either the cache lock or the entry's initialization lock.
pub(super) struct Handles {
    limit: usize,
    files: Mutex<Slots>,
    released: Condvar,
    #[cfg(test)]
    pub(super) opens: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    pub(super) waiting: Option<std::sync::mpsc::Sender<()>>,
    #[cfg(test)]
    pub(super) before_open: Option<OpenGate>,
}

impl Default for Handles {
    fn default() -> Self {
        Self::new(MAX_OPEN_FILES)
    }
}

impl Handles {
    fn new(limit: usize) -> Self {
        Self {
            limit,
            files: Mutex::default(),
            released: Condvar::new(),
            #[cfg(test)]
            opens: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            waiting: None,
            #[cfg(test)]
            before_open: None,
        }
    }

    pub(super) fn checkout(&self, path: &Path) -> Result<Lease<'_>> {
        let mut files = self.files.lock().map_err(lock_error)?;
        loop {
            if let Some(index) = files.iter().position(|(name, _)| name == path) {
                let entry = files.get(index).ok_or_else(lock_error_value)?;
                if let Some(handle) = &entry.1 {
                    let handle = Arc::clone(handle);
                    let entry = files.remove(index).ok_or_else(lock_error_value)?;
                    files.push_back(entry);
                    return Ok(Lease::new(self, handle));
                }
            } else if self.reserve(&mut files, path) {
                break;
            }
            // Only a checkout in flight or an outstanding lease can make
            // progress once no slot is available.
            if !files
                .iter()
                .any(|(_, file)| file.as_ref().is_none_or(|file| Arc::strong_count(file) > 1))
            {
                return Err(lock_error_value());
            }
            #[cfg(test)]
            if let Some(waiting) = &self.waiting {
                waiting.send(()).map_err(io::Error::other)?;
            }
            files = self.released.wait(files).map_err(lock_error)?;
        }
        drop(files);

        let opened = Self::open(
            path,
            #[cfg(test)]
            self,
        );
        let mut files = self.files.lock().map_err(lock_error)?;
        let (name, _) = files
            .iter()
            .position(|(name, _)| name == path)
            .and_then(|index| files.remove(index))
            .ok_or_else(lock_error_value)?;
        self.released.notify_all();
        let handle = Arc::new(opened?);
        files.push_back((name, Some(Arc::clone(&handle))));
        Ok(Lease::new(self, handle))
    }

    fn reserve(&self, files: &mut Slots, path: &Path) -> bool {
        if files.len() == self.limit {
            let Some(idle) = files.iter().position(|(_, file)| {
                file.as_ref()
                    .is_some_and(|file| Arc::strong_count(file) == 1)
            }) else {
                return false;
            };
            files.remove(idle);
        }
        files.push_back((path.to_owned(), None));
        true
    }

    fn open(path: &Path, #[cfg(test)] handles: &Self) -> Result<OpenFile> {
        #[cfg(test)]
        if let Some(before_open) = &handles.before_open {
            before_open(path)?;
        }
        let file = File::open(path)?;
        #[cfg(test)]
        handles
            .opens
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let identity = Identity::new(&file.metadata()?);
        Ok(OpenFile { file, identity })
    }

    #[cfg(test)]
    pub(super) fn with_limit(limit: usize) -> Self {
        Self::new(limit)
    }
}

pub(super) struct OpenFile {
    pub(super) file: File,
    pub(super) identity: Identity,
}

// Keep parsed offsets tied to the file they describe when a handle is reopened.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Identity {
    length: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    inode: (u64, u64),
}

impl Identity {
    fn new(metadata: &Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;

        Self {
            length: metadata.len(),
            modified: metadata.modified().ok(),
            #[cfg(unix)]
            inode: (metadata.dev(), metadata.ino()),
        }
    }
}

pub(super) struct Lease<'a> {
    cache: &'a Handles,
    handle: Option<Arc<OpenFile>>,
    discard: bool,
}

impl<'a> Lease<'a> {
    fn new(cache: &'a Handles, handle: Arc<OpenFile>) -> Self {
        Self {
            cache,
            handle: Some(handle),
            discard: false,
        }
    }

    pub(super) fn handle(&self) -> Result<&OpenFile> {
        self.handle.as_deref().ok_or_else(lock_error_value)
    }

    pub(super) fn discard(&mut self) {
        self.discard = true;
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        let mut files = self
            .cache
            .files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(handle) = self.handle.take() {
            if self.discard && Arc::strong_count(&handle) == 2 {
                files.retain(|(_, file)| {
                    file.as_ref().is_none_or(|file| !Arc::ptr_eq(file, &handle))
                });
            }
            drop(handle);
        }
        self.cache.released.notify_all();
    }
}

pub(super) fn lock_error<T>(_: std::sync::PoisonError<T>) -> io::Error {
    lock_error_value()
}

fn lock_error_value() -> io::Error {
    invalid("has unavailable table cache state")
}
