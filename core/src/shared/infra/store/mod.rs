//! Backlog on disk: `<project>/docs/spai/`, read and written safely even when
//! pi-spai, the sidebar or another `spai` writes at the same time.
//!
//! - Cross-process lock `.spai.lock` (`create_new`) around every write.
//! - New record files are written with `create_new`, so a file that appeared
//!   meanwhile (pi-spai has no cross-process lock) is never overwritten.
//! - Changes go through a temp file in the same folder plus rename.
//! - `.index.json` is rebuilt from the files on disk after every write, never
//!   patched (SPAI-004), and ids come from file names too (SPAI-009).
//! - Nothing is written outside the backlog folder; a record is deleted only by
//!   `delete`, and `lastId` in the index keeps its id from being used again.
//!
//! The store reads no clock: dates and times come in as parameters.

mod locate;
mod lock;
mod read;
mod renumber;
#[cfg(test)]
pub(crate) mod testdir;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_guard;
#[cfg(test)]
mod tests_write;
mod write;

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::shared::kernel::record::SpaiRecord;

pub use read::Listing;
pub use renumber::Renumbered;
pub use write::{Created, IndexReport};

/// Folder of the backlog inside a project.
pub const BACKLOG_DIR: &str = "docs/spai";
/// Name of the cross-process lock file.
pub const LOCK_FILE: &str = ".spai.lock";
/// Name of the derived index.
pub const INDEX_FILE: &str = ".index.json";

const LOCK_TIMEOUT: Duration = Duration::from_secs(5);
const LOCK_STALE_AFTER: Duration = Duration::from_secs(30);

/// A record together with the file it lives in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub path: PathBuf,
    pub file_name: String,
    pub record: SpaiRecord,
}

#[derive(Debug)]
pub enum StoreError {
    /// No `.git` above the working directory and no `--project`.
    NoBacklog(PathBuf),
    /// An id or path that is not a backlog id/file (`..`, outside the folder, ...).
    InvalidId(String),
    NotFound(String),
    /// Several files carry the same id; nothing is chosen silently.
    Ambiguous {
        id: String,
        files: Vec<PathBuf>,
    },
    LockTimeout(PathBuf),
    /// `renumber` of a record whose id no other file carries.
    NotDuplicated(String),
    /// The edit closure refused; the file is unchanged.
    Edit(String),
    /// No free id after the allowed number of attempts.
    IdExhausted,
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Index(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::NoBacklog(p) => write!(
                f,
                "no git repository above {}; pass --project <dir>",
                p.display()
            ),
            StoreError::InvalidId(s) => write!(f, "not a record id or backlog file: {s}"),
            StoreError::NotFound(s) => write!(f, "record not found: {s}"),
            StoreError::Ambiguous { id, files } => {
                write!(f, "{id} is in several files:")?;
                for file in files {
                    write!(f, " {}", file.display())?;
                }
                Ok(())
            }
            StoreError::NotDuplicated(id) => write!(f, "ID není duplicitní: {id}"),
            StoreError::LockTimeout(p) => write!(f, "backlog is locked: {}", p.display()),
            StoreError::Edit(m) => write!(f, "edit refused: {m}"),
            StoreError::IdExhausted => write!(f, "no free record id after 100 attempts"),
            StoreError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            StoreError::Index(m) => write!(f, "index: {m}"),
        }
    }
}

impl std::error::Error for StoreError {}

pub type Result<T> = std::result::Result<T, StoreError>;

pub(crate) fn io(path: &Path, source: std::io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// One project backlog. Cheap to build; the folder is created at the first write.
#[derive(Debug, Clone)]
pub struct Backlog {
    dir: PathBuf,
    lock_timeout: Duration,
    stale_after: Duration,
}

impl Backlog {
    /// Backlog folder of `project`, or of the nearest git root above `cwd`.
    pub fn locate(cwd: &Path, project: Option<&Path>) -> Result<Backlog> {
        locate::locate(cwd, project)
    }

    /// Backlog in exactly this folder (it is not required to exist yet).
    pub fn at(dir: &Path) -> Backlog {
        Backlog {
            dir: dir.to_path_buf(),
            lock_timeout: LOCK_TIMEOUT,
            stale_after: LOCK_STALE_AFTER,
        }
    }

    /// Different lock waiting time and abandoned-lock age (tests).
    pub fn with_lock_timing(mut self, timeout: Duration, stale_after: Duration) -> Backlog {
        self.lock_timeout = timeout;
        self.stale_after = stale_after;
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// All records plus the files that could not be read.
    pub fn list(&self) -> Result<Listing> {
        read::list(&self.dir)
    }

    /// One record by `SPAI-7`, `7`, `SPAI-007` or exact file path.
    pub fn find(&self, id_or_path: &str) -> Result<Stored> {
        read::find(&self.dir, id_or_path)
    }

    /// Writes a new record under the lock; the id is chosen here.
    pub fn create(&self, record: SpaiRecord, today: &str, now: &str) -> Result<Created> {
        self.create_guarded(record, today, now, || true, |_| {})?
            .ok_or_else(|| StoreError::Edit("write refused".to_string()))
    }

    /// Like [`create`](Backlog::create), with two calls made while the lock is
    /// held: `before` decides whether to write at all (`false`: nothing is
    /// written, `Ok(None)`), `after` sees the new record before anyone else can
    /// write. Neither may take this backlog's lock.
    pub fn create_guarded(
        &self,
        record: SpaiRecord,
        today: &str,
        now: &str,
        mut before: impl FnMut() -> bool,
        mut after: impl FnMut(&Created),
    ) -> Result<Option<Created>> {
        let guard = write::Guard {
            before: &mut before,
            after: &mut after,
        };
        write::create(self, record, today, now, &mut |_, _| {}, guard)
    }

    /// Changes a record atomically; an `Err` from `edit` leaves the file as it was.
    pub fn update<F>(&self, id_or_path: &str, now: &str, edit: F) -> Result<Stored>
    where
        F: FnOnce(&mut SpaiRecord) -> std::result::Result<(), String>,
    {
        write::update(self, id_or_path, now, edit)
    }

    /// Like [`update`](Backlog::update); `edit` also gets all records of the
    /// backlog, read under the same lock.
    pub fn update_with<F>(&self, id_or_path: &str, now: &str, edit: F) -> Result<Stored>
    where
        F: FnOnce(&mut SpaiRecord, &[Stored]) -> std::result::Result<(), String>,
    {
        write::update_with(self, id_or_path, now, edit)
    }

    /// Deletes a record file and rebuilds the index; the id is never handed out
    /// again (`lastId`). `under_lock` sees the deleted record while the lock is
    /// still held (the database row goes there). It may not take this lock.
    pub fn delete(
        &self,
        id_or_path: &str,
        now: &str,
        mut under_lock: impl FnMut(&Stored),
    ) -> Result<Stored> {
        write::delete(self, id_or_path, now, &mut under_lock)
    }

    /// Gives a record file the next free id (see [`Renumbered`]). `file` is a file
    /// name or path; only a duplicated id is renumbered, unless `force`.
    /// `under_lock` sees the result while the lock is still held.
    pub fn renumber(
        &self,
        file: &str,
        force: bool,
        now: &str,
        mut under_lock: impl FnMut(&Renumbered),
    ) -> Result<Renumbered> {
        renumber::renumber(self, file, force, now, &mut under_lock)
    }

    /// The record `renumber` would change, or the reason it refuses.
    pub fn renumber_check(&self, file: &str, force: bool) -> Result<Stored> {
        renumber::check(self, file, force)
    }

    /// The id a new record would get now.
    pub fn next_id(&self) -> Result<String> {
        renumber::next(self)
    }

    /// Groups of files that share an id; each group sorted by file name.
    pub fn duplicate_groups(&self) -> Result<Vec<Vec<Stored>>> {
        renumber::duplicate_groups(self)
    }

    /// Rebuilds `.index.json` from the files on disk.
    pub fn rebuild_index(&self, now: &str) -> Result<IndexReport> {
        write::rebuild_index(self, now)
    }

    pub(crate) fn timing(&self) -> (Duration, Duration) {
        (self.lock_timeout, self.stale_after)
    }

    #[cfg(test)]
    pub(crate) fn create_hooked(
        &self,
        record: SpaiRecord,
        today: &str,
        now: &str,
        hook: &mut dyn FnMut(&str, &Path),
    ) -> Result<Created> {
        let guard = write::Guard {
            before: &mut || true,
            after: &mut |_| {},
        };
        write::create(self, record, today, now, hook, guard)?
            .ok_or_else(|| StoreError::Edit("write refused".to_string()))
    }
}
