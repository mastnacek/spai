//! `create_guarded`: the two calls run while the backlog lock is held.

use std::cell::Cell;
use std::fs;

use super::testdir::TestDir;
use super::{Backlog, LOCK_FILE};
use crate::shared::kernel::record::SpaiRecord;

const TODAY: &str = "2026-11-20";
const NOW: &str = "2026-11-20 09:30:00";

fn record() -> SpaiRecord {
    SpaiRecord::new("", "Guarded")
}

#[test]
fn before_and_after_run_under_the_lock() {
    let t = TestDir::new();
    let backlog = Backlog::at(&t.path().join("docs/spai"));
    let lock = backlog.dir().join(LOCK_FILE);
    let (before_locked, after_locked) = (Cell::new(false), Cell::new(false));
    let seen = Cell::new(false);
    let created = backlog
        .create_guarded(
            record(),
            TODAY,
            NOW,
            || {
                before_locked.set(lock.exists());
                true
            },
            |c| {
                after_locked.set(lock.exists());
                seen.set(c.path.is_file() && c.id == "SPAI-001");
            },
        )
        .expect("create")
        .expect("written");
    assert_eq!(created.id, "SPAI-001");
    assert!(before_locked.get() && after_locked.get() && seen.get());
    assert!(!lock.exists(), "released afterwards");
}

#[test]
fn a_refusing_before_writes_nothing_and_skips_after() {
    let t = TestDir::new();
    let backlog = Backlog::at(&t.path().join("docs/spai"));
    let after_ran = Cell::new(false);
    let out = backlog
        .create_guarded(record(), TODAY, NOW, || false, |_| after_ran.set(true))
        .expect("guarded");
    assert!(out.is_none() && !after_ran.get());
    let files: Vec<_> = fs::read_dir(backlog.dir())
        .expect("dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(files.is_empty(), "{files:?}");
}
