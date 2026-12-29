use std::fs;
use std::path::Path;

use super::*;
use crate::shared::infra::projects::{Listed, Project};
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::model::{NoteType, Status};
use crate::shared::kernel::naming::file_name;
use crate::shared::kernel::record::{SpaiRecord, format_markdown};

fn put(dir: &Path, id: &str, title: &str, lang: Option<&str>) -> String {
    let mut r = SpaiRecord::new(id, title);
    r.kind = NoteType::Todo;
    r.status = Status::Todo;
    r.symbol = ".".to_string();
    r.timestamp = "2026-11-19 10:00:00".to_string();
    r.lang = lang.map(str::to_string);
    let name = file_name("2026-11-19", id, title);
    fs::create_dir_all(dir).expect("mkdir");
    fs::write(dir.join(&name), format_markdown(&r)).expect("write");
    name
}

fn project(root: &Path) -> Listed {
    Listed {
        project: Project {
            name: "demo".to_string(),
            root: root.to_path_buf(),
            spai_dir: root.join("docs/spai"),
        },
        sources: vec!["cwd".to_string(), "scan".to_string()],
    }
}

#[test]
fn counts_records_and_vectors_of_the_model() {
    let t = TestDir::new();
    let dir = t.path().join("docs/spai");
    let a = put(&dir, "SPAI-001", "first", Some("en"));
    let b = put(&dir, "SPAI-002", "second", Some("en"));
    let db = Db::open(&t.path().join("index.db")).expect("db");
    let root = root_key(t.path());
    db.upsert_vector(&root, &a, "m", &[1.0], "h")
        .expect("vector");
    db.upsert_vector(&root, &b, "other", &[1.0], "h")
        .expect("other model");
    db.upsert_vector(&root, "gone.md", "m", &[1.0], "h")
        .expect("gone");
    let report = run(&[project(t.path())], Some(&db), "m").expect("run");
    assert_eq!(report.projects.len(), 1);
    let row = &report.projects[0];
    assert_eq!(
        (row.name.as_str(), row.records, row.with_vector),
        ("demo", 2, 1)
    );
    assert_eq!(row.vectors, 1);
    assert_eq!(row.sources, ["cwd", "scan"]);
    assert_eq!((report.scanned_at.clone(), report.scan_ms), (None, None));
}

#[test]
fn no_database_and_empty_list() {
    let t = TestDir::new();
    put(&t.path().join("docs/spai"), "SPAI-001", "first", None);
    let report = run(&[project(t.path())], None, "m").expect("run");
    assert_eq!(report.projects[0].with_vector, 0);
    assert_eq!(report.projects[0].records, 1);
    assert!(run(&[], None, "m").expect("empty").projects.is_empty());
}
