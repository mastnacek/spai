use rusqlite::Connection;

use super::*;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::record::SpaiRecord;

fn row(path: &str, name: &str) -> ScannedRow {
    ScannedRow {
        path: path.to_string(),
        name: name.to_string(),
        source: "D:/root".to_string(),
    }
}

#[test]
fn scan_is_replaced_not_added_to() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("index.db")).expect("open");
    assert_eq!(db.scan_state().expect("state"), None);
    assert!(db.scanned_projects().expect("rows").is_empty());
    db.replace_scan(&[row("D:/b", "b"), row("D:/a", "a")], 1000, 42)
        .expect("first");
    db.replace_scan(&[row("D:/c", "c"), row("D:/a", "a")], 2000, 7)
        .expect("second");
    let paths: Vec<String> = db
        .scanned_projects()
        .expect("rows")
        .into_iter()
        .map(|r| r.path)
        .collect();
    assert_eq!(paths, ["D:/a", "D:/c"]);
    assert_eq!(
        db.scan_state().expect("state"),
        Some(ScanState { at: 2000, ms: 7 })
    );
}

#[test]
fn record_roots_are_distinct_and_sorted() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("index.db")).expect("open");
    let rec = SpaiRecord::new("SPAI-001", "x");
    for (root, file) in [("D:/b", "1.md"), ("D:/a", "1.md"), ("D:/a", "2.md")] {
        let meta = RecordMeta {
            project_root: root,
            file,
            title_en: None,
            text_hash: "h",
            file_mtime: 1,
            updated_at: "2026-11-20 10:00:00",
        };
        db.upsert_record(&meta, &rec).expect("upsert");
    }
    assert_eq!(db.record_roots().expect("roots"), ["D:/a", "D:/b"]);
}

#[test]
fn version_one_database_is_migrated_and_reads_as_empty_before() {
    let t = TestDir::new();
    let path = t.path().join("index.db");
    drop(Db::open(&path).expect("open"));
    let conn = Connection::open(&path).expect("raw");
    conn.execute_batch("DROP TABLE scanned_projects; DROP TABLE meta; DROP TABLE body_cs;")
        .expect("back to v1");
    conn.pragma_update(None, "user_version", 1).expect("set");
    drop(conn);
    let old = Db::open_existing(&path).expect("read").expect("some");
    assert!(old.scanned_projects().expect("rows").is_empty());
    assert_eq!(old.scan_state().expect("state"), None);
    drop(old);
    let db = Db::open(&path).expect("migrate");
    assert_eq!(db.version().expect("version"), SCHEMA_VERSION);
    db.replace_scan(&[row("D:/a", "a")], 5, 1).expect("scan");
}
