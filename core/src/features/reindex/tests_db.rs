//! Reindex and the database: models, deleted files, failures, full text.

use std::fs;

use super::tests::{MODEL, NOW, backlog, db, project, real, root, snapshot};
use super::*;
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::store::testdir::TestDir;

#[test]
fn other_model_gets_new_vectors_and_the_old_ones_stay() {
    let t = TestDir::new();
    let (en, _) = backlog(t.path());
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), "old/model");
    let old = database.vector(&root(&t), &en, "old/model").expect("old");
    let llm = FakeLlm::default();
    let report = real(&t, &database, &llm, MODEL);
    assert_eq!(report.totals.embedded, 2);
    assert_eq!(
        report.totals.translated, 0,
        "English titles are kept, only vectors are made again"
    );
    assert!(llm.translated.borrow().is_empty());
    assert_eq!(
        database.vector(&root(&t), &en, "old/model").expect("old"),
        old
    );
    assert!(
        database
            .vector(&root(&t), &en, MODEL)
            .expect("new")
            .is_some()
    );
    assert_eq!(
        database.models_of(&root(&t)).expect("models"),
        ["fake/embed", "old/model"]
    );
}

#[test]
fn deleted_file_loses_its_rows() {
    let t = TestDir::new();
    let (en, cs) = backlog(t.path());
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), MODEL);
    assert_eq!(database.search("index", 10).expect("hit").len(), 1);
    fs::remove_file(t.path().join("docs/spai").join(&en)).expect("rm own test file");
    real(&t, &database, &FakeLlm::default(), MODEL);
    assert_eq!(database.record_count(&root(&t)).expect("count"), 1);
    let hashes = database.vector_hashes(&root(&t), MODEL).expect("hashes");
    assert_eq!(hashes.keys().collect::<Vec<_>>(), [&cs]);
    assert!(database.search("index", 10).expect("gone").is_empty());
}

#[test]
fn full_text_finds_czech_and_english_titles_after_a_run() {
    let t = TestDir::new();
    let (en, cs) = backlog(t.path());
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), MODEL);
    let files = |q: &str| -> Vec<String> {
        database
            .search(q, 10)
            .expect("search")
            .into_iter()
            .map(|h| h.file)
            .collect()
    };
    assert_eq!(files("rejstrik"), std::slice::from_ref(&cs));
    assert_eq!(files("opravit"), std::slice::from_ref(&cs));
    assert_eq!(files("index"), [en]);
}

#[test]
fn failures_are_reported_and_the_rest_is_kept() {
    let t = TestDir::new();
    let (en, cs) = backlog(t.path());
    let database = db(&t);
    let llm = FakeLlm {
        fail_on: Some("rejstřík".to_string()),
        ..FakeLlm::default()
    };
    let report = real(&t, &database, &llm, MODEL);
    let p = &report.projects[0];
    assert_eq!((p.embedded, p.errors.len()), (1, 1));
    assert!(p.errors[0].contains("fake translate failure"));
    let hashes = database.vector_hashes(&root(&t), MODEL).expect("hashes");
    assert!(hashes.contains_key(&en) && !hashes.contains_key(&cs));
    let texts = database.record_texts(&root(&t)).expect("texts");
    assert_eq!(
        texts[&cs].title_en, None,
        "translation is tried again next time"
    );
    assert!(report.has_errors());
}

#[test]
fn without_a_client_or_database_nothing_is_written() {
    let t = TestDir::new();
    backlog(t.path());
    let before = snapshot(&t.path().join("docs/spai"));
    let report = run(&[project(t.path())], None, None, MODEL, false, NOW);
    assert!(report.has_errors());
    assert_eq!(snapshot(&t.path().join("docs/spai")), before);
    let database = db(&t);
    let report = run(
        &[project(t.path())],
        Some(&database),
        None,
        MODEL,
        false,
        NOW,
    );
    assert!(report.has_errors());
    assert_eq!(database.record_count(&root(&t)).expect("count"), 0);
    assert_eq!(snapshot(&t.path().join("docs/spai")), before);
}

#[test]
fn unreadable_record_keeps_its_rows() {
    let t = TestDir::new();
    let (en, _) = backlog(t.path());
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), MODEL);
    fs::write(t.path().join("docs/spai").join(&en), [0xff, 0xfe, 0x00]).expect("break own file");
    let report = real(&t, &database, &FakeLlm::default(), MODEL);
    assert_eq!(report.projects[0].unreadable, 1);
    assert!(
        database
            .record_texts(&root(&t))
            .expect("texts")
            .contains_key(&en)
    );
}
