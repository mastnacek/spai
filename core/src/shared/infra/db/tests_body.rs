use std::collections::HashSet;

use rusqlite::Connection;

use super::*;
use crate::shared::infra::store::testdir::TestDir;

#[test]
fn version_two_database_is_migrated_and_reads_no_czech_bodies_before() {
    let t = TestDir::new();
    let path = t.path().join("index.db");
    drop(Db::open(&path).expect("open"));
    let conn = Connection::open(&path).expect("raw");
    conn.execute_batch("DROP TABLE body_cs;")
        .expect("back to v2");
    conn.pragma_update(None, "user_version", 2).expect("set");
    drop(conn);
    let old = Db::open_existing(&path).expect("read").expect("some");
    assert_eq!(old.body_cs("C:/p", "a.md").expect("none"), None);
    assert!(old.body_hashes("C:/p").expect("empty").is_empty());
    drop(old);
    let db = Db::open(&path).expect("migrate");
    assert_eq!(db.version().expect("version"), SCHEMA_VERSION);
    db.upsert_body_cs("C:/p", "a.md", "h1", "cs text")
        .expect("store");
    db.upsert_body_cs("C:/p", "a.md", "h2", "cs text 2")
        .expect("replace");
    let got = db.body_cs("C:/p", "a.md").expect("read").expect("some");
    assert_eq!(
        (got.body_hash.as_str(), got.text.as_str()),
        ("h2", "cs text 2")
    );
    assert_eq!(db.body_hashes("C:/p").expect("hashes")["a.md"], "h2");
}

#[test]
fn delete_rename_and_prune_take_the_czech_body_along() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("index.db")).expect("open");
    for f in ["a.md", "b.md", "c.md"] {
        db.upsert_body_cs("C:/p", f, "h", "t").expect("store");
    }
    db.rename_record("C:/p", "a.md", "z.md").expect("rename");
    db.delete_record("C:/p", "b.md").expect("delete");
    assert_eq!(
        db.prune("C:/p", &HashSet::from(["z.md".to_string()]))
            .expect("prune"),
        1
    );
    let left: Vec<String> = db
        .body_hashes("C:/p")
        .expect("hashes")
        .into_keys()
        .collect();
    assert_eq!(left, ["z.md"]);
}
