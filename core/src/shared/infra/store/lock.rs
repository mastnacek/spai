//! Cross-process lock: `.spai.lock`, created with `create_new`.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{Backlog, LOCK_FILE, Result, StoreError, io};

const RETRY_EVERY: Duration = Duration::from_millis(15);

/// Held lock; the file is removed on drop, also after an error.
#[derive(Debug)]
pub(super) struct Lock {
    path: PathBuf,
}

impl Lock {
    /// Creates the backlog folder when missing and takes the lock, waiting up
    /// to the backlog's timeout. A lock file older than `stale_after` (by its
    /// modification time) is taken as abandoned and removed.
    pub(super) fn acquire(backlog: &Backlog) -> Result<Lock> {
        let (timeout, stale_after) = backlog.timing();
        fs::create_dir_all(backlog.dir()).map_err(|e| io(backlog.dir(), e))?;
        let path = backlog.dir().join(LOCK_FILE);
        let started = Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let secs = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    // Best effort: the content is only a hint for a human.
                    let _ = writeln!(file, "pid {} time {secs}", std::process::id());
                    return Ok(Lock { path });
                }
                // Windows answers `PermissionDenied` while the holder's delete
                // of the lock file is still pending: same as "locked".
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::AlreadyExists | ErrorKind::PermissionDenied
                    ) =>
                {
                    if is_abandoned(&path, stale_after) {
                        // Another waiter may have removed it first; both fine.
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                    if started.elapsed() >= timeout {
                        return Err(StoreError::LockTimeout(path));
                    }
                    sleep(RETRY_EVERY);
                }
                Err(e) => return Err(io(&path, e)),
            }
        }
    }
}

fn is_abandoned(path: &std::path::Path, stale_after: Duration) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age > stale_after)
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
