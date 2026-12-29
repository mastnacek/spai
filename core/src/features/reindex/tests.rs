use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::*;
use crate::shared::infra::db::{Db, root_key};
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::model::{NoteType, Status};
use crate::shared::kernel::naming::file_name;
use crate::shared::kernel::record::{SpaiRecord, format_markdown};

pub(super) fn put(dir: &Path, id: &str, title: &str, lang: Option<&str>) -> String {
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

pub(super) const NOW: &str = "2026-11-19 12:00:00";
pub(super) const MODEL: &str = "fake/embed";

pub(super) fn project(root: &Path) -> Project {
    Project {
        name: "demo".to_string(),
        root: root.to_path_buf(),
        spai_dir: root.join("docs/spai"),
    }
}

/// The central database of a test, in the test folder next to the project.
pub(super) fn db(t: &TestDir) -> Db {
    Db::open(&t.path().join("central/index.db")).expect("open db")
}

pub(super) fn root(t: &TestDir) -> String {
    root_key(t.path())
}

/// Every file of the folder with its bytes.
pub(super) fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut map = BTreeMap::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let bytes = fs::read(e.path()).expect("read");
            map.insert(e.file_name().to_string_lossy().into_owned(), bytes);
        }
    }
    map
}

pub(super) fn backlog(root: &Path) -> (String, String) {
    let dir = root.join("docs/spai");
    let en = put(&dir, "SPAI-001", "Fix the index", Some("en"));
    let cs = put(&dir, "SPAI-002", "Opravit rejstřík @api", None);
    (en, cs)
}

fn md_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    snapshot(&root.join("docs/spai"))
        .into_iter()
        .filter(|(n, _)| n.ends_with(".md"))
        .collect()
}

/// A real run with the fake client.
pub(super) fn real(t: &TestDir, db: &Db, llm: &FakeLlm, model: &str) -> Report {
    run(&[project(t.path())], Some(db), Some(llm), model, false, NOW)
}

#[test]
fn dry_run_counts_and_changes_nothing() {
    let t = TestDir::new();
    backlog(t.path());
    let before = snapshot(&t.path().join("docs/spai"));
    let report = run(&[project(t.path())], None, None, MODEL, true, NOW);
    let p = &report.projects[0];
    assert_eq!(
        (p.records, p.to_embed, p.to_translate, p.embed_calls),
        (2, 2, 1, 1)
    );
    assert_eq!(p.index_entries, None);
    assert_eq!(report.totals.to_embed, 2);
    assert!(!report.has_errors());
    assert_eq!(snapshot(&t.path().join("docs/spai")), before);
}

#[test]
fn dry_run_with_a_database_writes_nothing_into_it() {
    let t = TestDir::new();
    backlog(t.path());
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), MODEL);
    put(&t.path().join("docs/spai"), "SPAI-003", "Third", Some("en"));
    let report = run(
        &[project(t.path())],
        Some(&database),
        None,
        MODEL,
        true,
        NOW,
    );
    assert_eq!(
        (
            report.totals.records,
            report.totals.to_embed,
            report.totals.vectors
        ),
        (3, 1, 2)
    );
    assert_eq!(database.record_count(&root(&t)).expect("count"), 2);
}

#[test]
fn reindex_fills_the_database_and_changes_only_what_the_spec_allows() {
    let t = TestDir::new();
    let (en, cs) = backlog(t.path());
    let md_before = md_files(t.path());
    let database = db(&t);
    let llm = FakeLlm::default();
    let report = real(&t, &database, &llm, MODEL);
    let p = &report.projects[0];
    assert_eq!(
        (p.embedded, p.translated, p.vectors, p.index_entries),
        (2, 1, 2, Some(2))
    );
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let md_after = md_files(t.path());
    assert_eq!(md_after[&cs], md_before[&cs], "old Czech record is kept");
    let en_text = String::from_utf8(md_after[&en].clone()).expect("utf8");
    let en_before = String::from_utf8(md_before[&en].clone()).expect("utf8");
    assert_eq!(
        en_text,
        en_before.replace("lang: en\n", "lang: en\ntitle_cs: \"cs(Fix the index)\"\n"),
        "an English record only gets title_cs"
    );
    let names: Vec<String> = snapshot(&t.path().join("docs/spai")).into_keys().collect();
    assert!(names.contains(&".index.json".to_string()));
    assert!(!names.iter().any(|n| n.contains("vectors")), "{names:?}");
    let texts = database.record_texts(&root(&t)).expect("texts");
    assert_eq!(texts[&en].title_en.as_deref(), Some("Fix the index"));
    assert_eq!(
        texts[&cs].title_en.as_deref(),
        Some("en(Opravit rejstřík @api)")
    );
    assert_eq!(
        database.vector_hashes(&root(&t), MODEL).expect("h").len(),
        2
    );
    assert_eq!(
        llm.embedded.borrow().as_slice(),
        [
            "Todo: Fix the index []",
            "Todo: en(Opravit rejstřík @api) []"
        ]
    );
    assert_eq!(
        llm.translated.borrow().as_slice(),
        ["Fix the index", "Opravit rejstřík @api"]
    );
}

#[test]
fn second_run_calls_nothing() {
    let t = TestDir::new();
    backlog(t.path());
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), MODEL);
    let again = FakeLlm::default();
    let report = real(&t, &database, &again, MODEL);
    assert_eq!((report.totals.to_embed, report.totals.embedded), (0, 0));
    assert_eq!(report.totals.vectors, 2);
    assert!(again.embedded.borrow().is_empty() && again.translated.borrow().is_empty());
}

#[test]
fn changed_title_recomputes_only_that_vector() {
    let t = TestDir::new();
    let (en, _) = backlog(t.path());
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), MODEL);
    let dir = t.path().join("docs/spai");
    fs::remove_file(dir.join(&en)).expect("rm own test file");
    put(&dir, "SPAI-001", "Fix the index again", Some("en"));
    let llm = FakeLlm::default();
    let report = real(&t, &database, &llm, MODEL);
    assert_eq!((report.totals.embedded, report.totals.translated), (1, 0));
    assert_eq!(
        llm.embedded.borrow().as_slice(),
        ["Todo: Fix the index again []"]
    );
}
