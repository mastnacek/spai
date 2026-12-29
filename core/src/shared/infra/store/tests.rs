//! Locate, read, lock and boundary tests.

use std::fs;
use std::time::{Duration, SystemTime};

use super::testdir::TestDir;
use super::*;

const TODAY: &str = "2026-11-19";
const NOW: &str = "2026-11-19 10:00:00";

fn record(title: &str) -> SpaiRecord {
    SpaiRecord::new("", title)
}

fn write_record(backlog: &Backlog, name: &str, id: &str, title: &str) {
    fs::create_dir_all(backlog.dir()).expect("ok");
    let text = crate::shared::kernel::record::format_markdown(&SpaiRecord::new(id, title));
    fs::write(backlog.dir().join(name), text).expect("ok");
}

#[test]
fn locate_finds_git_root_from_subfolder() {
    let t = TestDir::new();
    fs::create_dir_all(t.path().join(".git")).expect("ok");
    let sub = t.path().join("a/b");
    fs::create_dir_all(&sub).expect("ok");
    let b = Backlog::locate(&sub, None).expect("ok");
    assert_eq!(b.dir(), t.path().join("docs/spai"));
    assert!(
        !b.dir().exists(),
        "folder is created only at the first write"
    );
}

#[test]
fn locate_accepts_git_file_of_a_worktree() {
    let t = TestDir::new();
    fs::write(t.path().join(".git"), "gitdir: elsewhere").expect("ok");
    let b = Backlog::locate(t.path(), None).expect("ok");
    assert_eq!(b.dir(), t.path().join("docs/spai"));
}

#[test]
fn locate_without_git_is_an_error_and_creates_nothing() {
    let t = TestDir::new();
    let err = Backlog::locate(t.path(), None);
    // Only meaningful when no ancestor of the system temp folder is a repo.
    if !t.path().ancestors().any(|d| d.join(".git").exists()) {
        assert!(matches!(err, Err(StoreError::NoBacklog(_))));
    }
    assert!(!t.path().join("docs").exists());
}

#[test]
fn locate_prefers_project() {
    let t = TestDir::new();
    fs::create_dir_all(t.path().join(".git")).expect("ok");
    let other = TestDir::new();
    let b = Backlog::locate(t.path(), Some(other.path())).expect("ok");
    assert_eq!(b.dir(), other.path().join("docs/spai"));
}

#[test]
fn list_skips_dot_files_and_reports_unreadable() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    write_record(&b, "2026-01-01-SPAI-001-ok.md", "SPAI-001", "ok");
    write_record(&b, ".hidden.md", "SPAI-009", "hidden");
    fs::write(
        b.dir().join("2026-01-01-SPAI-002-bad.md"),
        [0xff, 0xfe, 0x00],
    )
    .expect("ok");
    fs::write(b.dir().join("notes.txt"), "x").expect("ok");
    let l = b.list().expect("ok");
    assert_eq!(l.records.len(), 1);
    assert_eq!(l.records[0].record.id, "SPAI-001");
    assert_eq!(l.errors.len(), 1);
    assert!(l.errors[0].0.ends_with("2026-01-01-SPAI-002-bad.md"));
}

#[test]
fn list_of_missing_folder_is_empty() {
    let t = TestDir::new();
    let l = Backlog::at(&t.path().join("nope")).list().expect("ok");
    assert!(l.records.is_empty() && l.errors.is_empty());
}

#[test]
fn find_accepts_all_id_spellings_and_path() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    write_record(&b, "2026-01-01-SPAI-007-x.md", "SPAI-007", "x");
    for arg in ["SPAI-7", "7", "SPAI-007", "spai-7"] {
        assert_eq!(b.find(arg).expect("ok").record.id, "SPAI-007", "{arg}");
    }
    let path = b.dir().join("2026-01-01-SPAI-007-x.md");
    assert_eq!(
        b.find(path.to_str().expect("ok")).expect("ok").record.id,
        "SPAI-007"
    );
    assert!(matches!(b.find("8"), Err(StoreError::NotFound(_))));
}

#[test]
fn find_with_two_files_of_one_id_lists_them() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    write_record(&b, "2026-01-01-SPAI-005-a.md", "SPAI-005", "a");
    write_record(&b, "2026-01-02-SPAI-005-b.md", "SPAI-005", "b");
    match b.find("SPAI-5") {
        Err(StoreError::Ambiguous { files, .. }) => assert_eq!(files.len(), 2),
        other => panic!("expected Ambiguous, got {other:?}"),
    }
}

#[test]
fn ids_outside_the_backlog_are_rejected_and_nothing_is_written() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    write_record(&b, "2026-01-01-SPAI-001-a.md", "SPAI-001", "a");
    let outside = t.path().join("docs/outside.md");
    fs::write(&outside, "keep").expect("ok");
    let abs = outside.to_str().expect("ok").to_string();
    for arg in [
        "../outside.md",
        "..",
        "SPAI-1/../x",
        abs.as_str(),
        "/etc/passwd.md",
    ] {
        assert!(b.find(arg).is_err(), "{arg}");
        let r = b.update(arg, NOW, |r| {
            r.title = "changed".into();
            Ok(())
        });
        assert!(r.is_err(), "{arg}");
    }
    assert_eq!(fs::read_to_string(&outside).expect("ok"), "keep");
    let names: Vec<_> = fs::read_dir(t.path().join("docs"))
        .expect("ok")
        .map(|e| e.expect("ok").file_name())
        .collect();
    assert_eq!(names.len(), 2, "only spai/ and outside.md: {names:?}");
}

#[test]
fn abandoned_lock_is_taken_over() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    fs::create_dir_all(b.dir()).expect("ok");
    let lock = b.dir().join(LOCK_FILE);
    fs::write(&lock, "pid 1 time 0").expect("ok");
    let old = SystemTime::now() - Duration::from_secs(120);
    fs::File::options()
        .write(true)
        .open(&lock)
        .expect("ok")
        .set_modified(old)
        .expect("ok");
    let created = b
        .create(record("after stale lock"), TODAY, NOW)
        .expect("ok");
    assert_eq!(created.id, "SPAI-001");
    assert!(!lock.exists(), "lock is released");
}

#[test]
fn fresh_lock_is_respected() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"))
        .with_lock_timing(Duration::from_millis(150), Duration::from_secs(30));
    fs::create_dir_all(b.dir()).expect("ok");
    let lock = b.dir().join(LOCK_FILE);
    fs::write(&lock, "pid 1 time 0").expect("ok");
    let r = b.create(record("blocked"), TODAY, NOW);
    assert!(matches!(r, Err(StoreError::LockTimeout(_))));
    assert!(lock.exists(), "someone else's lock stays");
    assert_eq!(b.list().expect("ok").records.len(), 0);
}

#[test]
fn lock_is_released_after_a_failed_edit() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    b.create(record("x"), TODAY, NOW).expect("ok");
    let r = b.update("1", NOW, |_| Err("no".into()));
    assert!(matches!(r, Err(StoreError::Edit(_))));
    assert!(!b.dir().join(LOCK_FILE).exists());
}
