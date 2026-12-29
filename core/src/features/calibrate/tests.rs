use std::fs;
use std::path::Path;

use super::*;
use crate::shared::infra::db::{Db, RecordMeta, root_key};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::model::{NoteType, Status};
use crate::shared::kernel::naming::file_name;
use crate::shared::kernel::record::{SpaiRecord, format_markdown};

fn put(dir: &Path, id: &str, title: &str, db: &Db, root: &Path) -> String {
    let mut r = SpaiRecord::new(id, title);
    r.kind = NoteType::Todo;
    r.status = Status::Todo;
    r.symbol = ".".to_string();
    r.timestamp = "2026-11-19 10:00:00".to_string();
    r.lang = Some("en".to_string());
    let name = file_name("2026-11-19", id, title);
    fs::create_dir_all(dir).expect("mkdir");
    fs::write(dir.join(&name), format_markdown(&r)).expect("write");
    let meta = RecordMeta {
        project_root: &root_key(root),
        file: &name,
        title_en: Some(title),
        text_hash: "h",
        file_mtime: 0,
        updated_at: "2026-11-19 12:00:00",
    };
    db.upsert_record(&meta, &r).expect("record");
    name
}

fn project(root: &Path, name: &str) -> Project {
    Project {
        name: name.to_string(),
        root: root.to_path_buf(),
        spai_dir: root.join("docs/spai"),
    }
}

/// Project whose records get the given vectors (rows go to `db`).
fn make(db: &Db, root: &Path, name: &str, model: &str, items: &[(&str, Vec<f32>)]) -> Project {
    let dir = root.join("docs/spai");
    for (i, (title, vector)) in items.iter().enumerate() {
        let file = put(&dir, &format!("SPAI-{:03}", i + 1), title, db, root);
        db.upsert_vector(&root_key(root), &file, model, vector, "h")
            .expect("vector");
    }
    project(root, name)
}

fn angle(deg: f32) -> Vec<f32> {
    vec![deg.to_radians().cos(), deg.to_radians().sin()]
}

#[test]
fn counts_pairs_buckets_and_bands() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("index.db")).expect("db");
    let a = make(
        &db,
        &t.path().join("a"),
        "a",
        "m",
        &[("same one", angle(0.0)), ("same two", angle(0.0))],
    );
    let b = make(
        &db,
        &t.path().join("b"),
        "b",
        "m",
        &[("near", angle(45.0)), ("far", angle(90.0))],
    );
    let report = run(&[a, b], Some(&db), "m").expect("run");
    assert_eq!(report.vectors, 4);
    assert_eq!(report.pairs, 6);
    assert_eq!(report.histogram.iter().map(|b| b.count).sum::<usize>(), 6);
    let top = report.bands.last().expect("bands");
    assert_eq!((top.from, top.to), (0.85, None));
    assert_eq!(top.count, 1, "only the identical pair");
    assert_eq!(top.examples.len(), 1);
    let ex = &top.examples[0];
    assert_eq!((ex.a.project.as_str(), ex.a.id.as_str()), ("a", "SPAI-001"));
    assert!(ex.a.text.starts_with("Todo: same"), "{}", ex.a.text);
    // cos(45 deg) = 0.707 lands in 0.70-0.75: pairs 0/45 twice and 45/90.
    let band = report
        .bands
        .iter()
        .find(|b| b.from == 0.7)
        .expect("0.70 band");
    assert_eq!(band.to, Some(0.75));
    assert_eq!(band.count, 3);
    assert_eq!(report.bands.first().map(|b| b.from), Some(0.5));
    assert_eq!(report.bands.len(), 8);
}

#[test]
fn examples_are_limited_per_band() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("index.db")).expect("db");
    let items: Vec<(&str, Vec<f32>)> = (0..8).map(|_| ("dup", angle(0.0))).collect();
    let p = make(&db, t.path(), "p", "m", &items);
    let report = run(&[p], Some(&db), "m").expect("run");
    let top = report.bands.last().expect("bands");
    assert_eq!(top.count, 28);
    assert_eq!(top.examples.len(), EXAMPLES_PER_BAND);
}

#[test]
fn other_model_is_skipped_and_empty_is_fine() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("index.db")).expect("db");
    let old = make(
        &db,
        &t.path().join("old"),
        "old",
        "other/model",
        &[("x", angle(0.0)), ("y", angle(0.0))],
    );
    let report = run(&[old], Some(&db), "m").expect("run");
    assert_eq!((report.vectors, report.pairs), (0, 0));
    assert_eq!(report.skipped_projects, ["old"]);
    assert!(report.histogram.is_empty());
    assert_eq!(run(&[], Some(&db), "m").expect("empty").pairs, 0);
    assert_eq!(run(&[], None, "m").expect("no db").vectors, 0);
}
