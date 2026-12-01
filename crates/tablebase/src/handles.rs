use std::{
    collections::{HashSet, VecDeque},
    fs::{File, Metadata},
    io::{self, Result},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    time::SystemTime,
};

use crate::read::invalid;

const MAX_OPEN_FILES: usize = 128;

#[derive(Default)]
struct Slots {
    ready: VecDeque<(PathBuf, Arc<OpenFile>)>,
    opening: HashSet<PathBuf>,
}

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
            if let Some(index) = files.ready.iter().position(|(name, _)| name == path) {
                let entry = files.ready.remove(index).ok_or_else(lock_error_value)?;
                let handle = Arc::clone(&entry.1);
                files.ready.push_back(entry);
                return Ok(Lease::new(self, handle));
            }
            if self.reserve(&mut files, path) {
                break;
            }
            // Only a checkout in flight or an outstanding lease can make
            // progress once no slot is available.
            if self.limit == 0 {
                return Err(lock_error_value());
            }
            #[cfg(test)]
            if let Some(waiting) = &self.waiting {
                waiting.send(()).map_err(io::Error::other)?;
            }
            #[cfg(not(test))]
            {
                files = self.released.wait(files).map_err(lock_error)?;
            }
            #[cfg(test)]
            {
                let (guard, result) = self
                    .released
                    .wait_timeout(files, crate::TEST_TIMEOUT)
                    .map_err(lock_error)?;
                if result.timed_out() {
                    return Err(io::Error::other("timed out waiting for a table cache slot"));
                }
                files = guard;
            }
        }
        drop(files);
        let reservation = Reservation {
            cache: self,
            path: Some(path),
        };

        let opened = Self::open(
            path,
            #[cfg(test)]
            self,
        )?;
        reservation.publish(opened)
    }

    fn reserve(&self, files: &mut Slots, path: &Path) -> bool {
        if files.opening.contains(path) {
            return false;
        }
        if files.ready.len() + files.opening.len() == self.limit {
            let Some(idle) = files
                .ready
                .iter()
                .position(|(_, file)| Arc::strong_count(file) == 1)
            else {
                return false;
            };
            files.ready.remove(idle);
        }
        files.opening.insert(path.to_owned())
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

struct Reservation<'cache, 'path> {
    cache: &'cache Handles,
    path: Option<&'path Path>,
}

impl<'cache> Reservation<'cache, '_> {
    fn publish(mut self, opened: OpenFile) -> Result<Lease<'cache>> {
        let mut files = self.cache.files.lock().map_err(lock_error)?;
        let path = self.path.take().ok_or_else(lock_error_value)?;
        let name = files.opening.take(path);
        self.cache.released.notify_all();
        let name = name.ok_or_else(lock_error_value)?;
        let handle = Arc::new(opened);
        files.ready.push_back((name, Arc::clone(&handle)));
        Ok(Lease::new(self.cache, handle))
    }
}

impl Drop for Reservation<'_, '_> {
    fn drop(&mut self) {
        if let Some(path) = self.path {
            let mut files = self
                .cache
                .files
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            files.opening.remove(path);
            self.cache.released.notify_all();
        }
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
                files.ready.retain(|(_, file)| !Arc::ptr_eq(file, &handle));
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
