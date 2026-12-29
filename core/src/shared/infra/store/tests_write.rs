//! Create, update, index and concurrency tests.

use std::collections::HashSet;
use std::fs;
use std::sync::Arc;
use std::thread;

use super::testdir::TestDir;
use super::*;
use crate::shared::kernel::index::Index;
use crate::shared::kernel::model::Status;
use crate::shared::kernel::naming::file_name;
use crate::shared::kernel::record::format_markdown;

const TODAY: &str = "2026-11-19";
const NOW: &str = "2026-11-19 10:00:00";

fn record(title: &str) -> SpaiRecord {
    SpaiRecord::new("", title)
}

fn read_index(b: &Backlog) -> Index {
    Index::from_json(&fs::read_to_string(b.dir().join(INDEX_FILE)).expect("ok")).expect("ok")
}

fn md_files(b: &Backlog) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(b.dir())
        .expect("ok")
        .map(|e| e.expect("ok").file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".md"))
        .collect();
    v.sort();
    v
}

#[test]
fn create_makes_folder_file_and_index() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    let c = b.create(record("First thing"), TODAY, NOW).expect("ok");
    assert_eq!(c.id, "SPAI-001");
    assert!(c.path.ends_with("2026-11-19-SPAI-001-first-thing.md"));
    let stored = b.find("1").expect("ok");
    assert_eq!(stored.record.title, "First thing");
    assert_eq!(stored.record.timestamp, NOW);
    let idx = read_index(&b);
    assert_eq!(idx.last_updated, NOW);
    assert_eq!(idx.records.len(), 1);
    assert_eq!(idx.records[0].file, "2026-11-19-SPAI-001-first-thing.md");
    assert_eq!(
        c.path.parent().expect("ok"),
        b.dir(),
        "only inside the backlog"
    );
}

#[test]
fn stale_index_does_not_reuse_a_file_id() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    fs::create_dir_all(b.dir()).expect("ok");
    let text = format_markdown(&SpaiRecord::new("SPAI-012", "old"));
    fs::write(b.dir().join("2026-01-01-SPAI-012-old.md"), text).expect("ok");
    fs::write(
        b.dir().join(INDEX_FILE),
        "{\"version\":1,\"lastUpdated\":\"t\",\"records\":[]}",
    )
    .expect("ok");
    assert_eq!(
        b.create(record("new"), TODAY, NOW).expect("ok").id,
        "SPAI-013"
    );
    let ids: Vec<_> = read_index(&b).records.into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["SPAI-012", "SPAI-013"], "index rebuilt from files");
}

#[test]
fn id_known_only_to_the_index_is_not_reused() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    fs::create_dir_all(b.dir()).expect("ok");
    let entry = r#"{"id":"SPAI-020","title":"gone","type":"Note","status":"note","symbol":"","timestamp":"t","tags":[],"file":"gone.md"}"#;
    let idx = format!("{{\"version\":1,\"lastUpdated\":\"t\",\"records\":[{entry}]}}");
    fs::write(b.dir().join(INDEX_FILE), idx).expect("ok");
    assert_eq!(
        b.create(record("n"), TODAY, NOW).expect("ok").id,
        "SPAI-021"
    );
}

#[test]
fn foreign_file_created_meanwhile_is_not_overwritten() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    let mut first = true;
    let mut foreign_path = None;
    let c = b
        .create_hooked(record("Race"), TODAY, NOW, &mut |id, dir| {
            if std::mem::take(&mut first) {
                let p = dir.join(file_name(TODAY, id, "Race"));
                fs::write(&p, "FOREIGN").expect("ok");
                foreign_path = Some(p);
            }
        })
        .expect("ok");
    assert_eq!(c.id, "SPAI-002");
    assert_eq!(
        fs::read_to_string(foreign_path.expect("ok")).expect("ok"),
        "FOREIGN"
    );
    assert_eq!(md_files(&b).len(), 2);
}

#[test]
fn foreign_file_with_same_id_and_other_slug_is_kept_and_ours_moves_on() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    let foreign_name = "2026-11-19-SPAI-001-other-slug.md";
    let foreign_text = format_markdown(&SpaiRecord::new("SPAI-001", "Other slug"));
    let mut first = true;
    let c = b
        .create_hooked(record("Ours"), TODAY, NOW, &mut |_, dir| {
            if std::mem::take(&mut first) {
                fs::write(dir.join(foreign_name), &foreign_text).expect("ok");
            }
        })
        .expect("ok");
    assert_eq!(c.id, "SPAI-002");
    assert_eq!(
        fs::read_to_string(b.dir().join(foreign_name)).expect("ok"),
        foreign_text
    );
    assert_eq!(md_files(&b).len(), 2, "our first attempt was withdrawn");
    let ids: Vec<_> = read_index(&b).records.into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["SPAI-001", "SPAI-002"]);
}

#[test]
fn update_keeps_unknown_keys_crlf_and_other_files() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    fs::create_dir_all(b.dir()).expect("ok");
    let mut r = SpaiRecord::new("SPAI-001", "crlf one");
    r.crlf = true;
    r.extra = vec!["area: Notes".to_string()];
    let name = "2026-01-01-SPAI-001-crlf-one.md";
    fs::write(b.dir().join(name), format_markdown(&r)).expect("ok");
    let other = format_markdown(&SpaiRecord::new("SPAI-002", "other"));
    fs::write(b.dir().join("2026-01-01-SPAI-002-other.md"), &other).expect("ok");

    b.update("SPAI-1", NOW, |r| {
        r.status = Status::Done;
        Ok(())
    })
    .expect("ok");

    let after = fs::read_to_string(b.dir().join(name)).expect("ok");
    assert!(after.contains("\r\n") && !after.replace("\r\n", "").contains('\n'));
    assert!(after.contains("area: Notes"));
    assert!(after.contains("status: done"));
    let back = b.find("1").expect("ok").record;
    assert_eq!(back.status, Status::Done);
    assert_eq!(
        fs::read_to_string(b.dir().join("2026-01-01-SPAI-002-other.md")).expect("ok"),
        other
    );
    let idx = read_index(&b);
    let row = idx.records.iter().find(|e| e.id == "SPAI-001").expect("ok");
    assert_eq!(row.status, "done");
    assert!(
        fs::read_dir(b.dir()).expect("ok").all(|e| !e
            .expect("ok")
            .file_name()
            .to_string_lossy()
            .contains("tmp")),
        "no temp file left"
    );
}

#[test]
fn failing_edit_leaves_the_file_untouched() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    let c = b.create(record("keep me"), TODAY, NOW).expect("ok");
    let before = fs::read(&c.path).expect("ok");
    let r = b.update("1", NOW, |rec| {
        rec.title = "half done".into();
        Err("changed my mind".into())
    });
    assert!(matches!(r, Err(StoreError::Edit(m)) if m == "changed my mind"));
    assert_eq!(fs::read(&c.path).expect("ok"), before);
}

#[test]
fn rebuild_index_reads_the_disk_and_reports_bad_files() {
    let t = TestDir::new();
    let b = Backlog::at(&t.path().join("docs/spai"));
    b.create(record("a"), TODAY, NOW).expect("ok");
    b.create(record("b"), TODAY, NOW).expect("ok");
    fs::remove_file(b.dir().join(INDEX_FILE)).expect("ok");
    fs::write(b.dir().join("2026-01-01-SPAI-009-bad.md"), [0xff, 0xff]).expect("ok");
    let rep = b.rebuild_index("2026-11-20 08:00:00").expect("ok");
    assert_eq!((rep.entries, rep.errors.len()), (2, 1));
    assert_eq!(read_index(&b).last_updated, "2026-11-20 08:00:00");
}

#[test]
fn eight_threads_create_forty_distinct_records() {
    let t = TestDir::new();
    let b = Arc::new(Backlog::at(&t.path().join("docs/spai")));
    let handles: Vec<_> = (0..8)
        .map(|th| {
            let b = Arc::clone(&b);
            thread::spawn(move || {
                (0..5)
                    .map(|n| {
                        let title = format!("thread {th} item {n}");
                        b.create(record(&title), TODAY, NOW).expect("ok").id
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let ids: Vec<String> = handles
        .into_iter()
        .flat_map(|h| h.join().expect("ok"))
        .collect();
    assert_eq!(ids.len(), 40);
    assert_eq!(
        ids.iter().collect::<HashSet<_>>().len(),
        40,
        "all ids differ"
    );
    assert_eq!(md_files(&b).len(), 40);
    assert_eq!(read_index(&b).records.len(), 40);
    assert!(!b.dir().join(LOCK_FILE).exists());
}
