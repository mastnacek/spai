//! Reindex and the record files: `pending` tokens, `title_cs`, idempotence.

use std::fs;
use std::path::Path;

use super::tests::{MODEL, NOW, db, project, real, snapshot};
use super::*;
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::model::{NoteType, Status};
use crate::shared::kernel::naming::file_name;
use crate::shared::kernel::record::{SpaiRecord, format_markdown, parse_markdown, with_spai_line};

fn spai_dir(t: &TestDir) -> std::path::PathBuf {
    t.path().join("docs/spai")
}

/// A record file with the SPAI line in the body, pending tokens and a foreign key.
fn put(dir: &Path, id: &str, title: &str, edit: impl FnOnce(&mut SpaiRecord)) -> String {
    let mut r = SpaiRecord::new(id, title);
    r.kind = NoteType::Todo;
    r.status = Status::Todo;
    r.symbol = ".".to_string();
    r.timestamp = "2026-11-19 10:00:00".to_string();
    r.tags = vec!["bug".to_string()];
    r.extra = vec!["area: Notes".to_string()];
    edit(&mut r);
    r.body = with_spai_line(&r, "Own notes stay.");
    let name = file_name("2026-11-19", id, title);
    fs::create_dir_all(dir).expect("mkdir");
    fs::write(dir.join(&name), format_markdown(&r)).expect("write");
    name
}

fn read(t: &TestDir, name: &str) -> SpaiRecord {
    let text = fs::read_to_string(spai_dir(t).join(name)).expect("read");
    parse_markdown(&text)
}

fn pending(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn translate_en_rewrites_title_heading_line_and_keeps_the_rest() {
    let t = TestDir::new();
    let name = put(&spai_dir(&t), "SPAI-001", "Opravit rejstřík", |r| {
        r.pending = pending(&["translate_en", "embed", "future_token"]);
    });
    let database = db(&t);
    let report = real(&t, &database, &FakeLlm::default(), MODEL);
    let p = &report.projects[0];
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    assert_eq!((p.files_translated, p.titles_cs), (1, 0));
    let r = read(&t, &name);
    assert_eq!(r.title, "en(Opravit rejstřík)");
    assert_eq!(r.title_cs.as_deref(), Some("Opravit rejstřík"));
    assert_eq!(r.lang.as_deref(), Some("en"));
    assert_eq!(
        r.pending,
        ["future_token"],
        "embed done, unknown token kept"
    );
    assert_eq!(r.extra, ["area: Notes"]);
    assert!(
        r.body
            .starts_with(". en(Opravit rejstřík) :bug:\n\nOwn notes stay.")
    );
    assert!(
        r.body
            .ends_with("## Původní znění\n\n. Opravit rejstřík :bug:")
    );
    let text = fs::read_to_string(spai_dir(&t).join(&name)).expect("read");
    assert!(text.contains("# SPAI-001: en(Opravit rejstřík)"));
}

#[test]
fn retitle_en_follows_the_czech_title_and_leaves_it_alone() {
    let t = TestDir::new();
    let name = put(&spai_dir(&t), "SPAI-001", "Fix the index", |r| {
        r.lang = Some("en".to_string());
        r.title_cs = Some("Oprav rejstřík".to_string());
        r.pending = pending(&["retitle_en"]);
    });
    let llm = FakeLlm::default();
    let report = real(&t, &db(&t), &llm, MODEL);
    assert_eq!(report.projects[0].files_retitled, 1);
    let r = read(&t, &name);
    assert_eq!(r.title, "en(Oprav rejstřík)");
    assert_eq!(r.title_cs.as_deref(), Some("Oprav rejstřík"));
    assert!(r.pending.is_empty());
    assert!(
        r.body
            .starts_with(". en(Oprav rejstřík) :bug:\n\nOwn notes stay.")
    );
    assert_eq!(
        llm.translated.borrow().as_slice(),
        ["Oprav rejstřík", "Own notes stay."],
        "the title, then the text of the body for the Czech display copy"
    );
    let text = fs::read_to_string(spai_dir(&t).join(&name)).expect("read");
    assert!(!text.contains("pending"));
}

#[test]
fn translate_cs_and_missing_title_cs_are_filled() {
    let t = TestDir::new();
    let dir = spai_dir(&t);
    let a = put(&dir, "SPAI-001", "Fix the index", |r| {
        r.lang = Some("en".to_string());
        r.pending = pending(&["translate_cs"]);
    });
    let b = put(&dir, "SPAI-002", "Old pi-spai record", |_| {});
    let c = put(&dir, "SPAI-003", "Starý český záznam", |_| {});
    let c_before = fs::read(dir.join(&c)).expect("read");
    let report = real(&t, &db(&t), &FakeLlm::default(), MODEL);
    assert_eq!(report.projects[0].titles_cs, 2);
    assert_eq!(read(&t, &a).title_cs.as_deref(), Some("cs(Fix the index)"));
    assert!(read(&t, &a).pending.is_empty());
    assert_eq!(
        read(&t, &b).title_cs.as_deref(),
        Some("cs(Old pi-spai record)")
    );
    assert_eq!(read(&t, &b).title, "Old pi-spai record");
    assert_eq!(
        fs::read(dir.join(&c)).expect("read"),
        c_before,
        "Czech stays"
    );
}

#[test]
fn embed_token_goes_when_the_vector_is_stored() {
    let t = TestDir::new();
    let name = put(&spai_dir(&t), "SPAI-001", "Fix the index", |r| {
        r.lang = Some("en".to_string());
        r.title_cs = Some("Oprav rejstřík".to_string());
        r.pending = pending(&["embed"]);
    });
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), MODEL);
    assert!(read(&t, &name).pending.is_empty());
    let failing = FakeLlm {
        fail_on: Some("Todo".to_string()),
        ..FakeLlm::default()
    };
    let t2 = TestDir::new();
    let name2 = put(&spai_dir(&t2), "SPAI-001", "Fix the index", |r| {
        r.lang = Some("en".to_string());
        r.title_cs = Some("Oprav rejstřík".to_string());
        r.pending = pending(&["embed"]);
    });
    let report = real(&t2, &db(&t2), &failing, MODEL);
    assert!(report.has_errors());
    assert_eq!(
        read(&t2, &name2).pending,
        ["embed"],
        "no vector, token stays"
    );
}

#[test]
fn failed_translation_changes_no_file_and_keeps_the_token() {
    let t = TestDir::new();
    let name = put(&spai_dir(&t), "SPAI-001", "Opravit rejstřík", |r| {
        r.pending = pending(&["translate_en", "embed"]);
    });
    let before = fs::read(spai_dir(&t).join(&name)).expect("read");
    let llm = FakeLlm {
        fail_on: Some("rejstřík".to_string()),
        ..FakeLlm::default()
    };
    let report = real(&t, &db(&t), &llm, MODEL);
    assert!(report.has_errors());
    assert_eq!(fs::read(spai_dir(&t).join(&name)).expect("read"), before);
}

#[test]
fn without_a_client_nothing_changes_and_dry_run_only_counts() {
    let t = TestDir::new();
    put(&spai_dir(&t), "SPAI-001", "Opravit rejstřík", |r| {
        r.pending = pending(&["translate_en", "embed"]);
    });
    put(&spai_dir(&t), "SPAI-002", "Fix it", |r| {
        r.lang = Some("en".to_string());
    });
    let before = snapshot(&spai_dir(&t));
    let offline = run(&[project(t.path())], None, None, MODEL, false, NOW);
    assert!(offline.has_errors());
    let dry = run(&[project(t.path())], None, None, MODEL, true, NOW);
    assert_eq!(dry.totals.to_fix, 2);
    assert_eq!(snapshot(&spai_dir(&t)), before);
}

#[test]
fn second_run_is_empty() {
    let t = TestDir::new();
    let dir = spai_dir(&t);
    put(&dir, "SPAI-001", "Opravit rejstřík", |r| {
        r.pending = pending(&["translate_en", "embed"]);
    });
    put(&dir, "SPAI-002", "Fix it", |r| {
        r.pending = pending(&["translate_cs", "embed"]);
    });
    let database = db(&t);
    real(&t, &database, &FakeLlm::default(), MODEL);
    let after_first = snapshot(&dir);
    let again = FakeLlm::default();
    let report = real(&t, &database, &again, MODEL);
    let totals = &report.totals;
    assert_eq!(
        (
            totals.to_fix,
            totals.titles_cs,
            totals.files_translated,
            totals.embedded
        ),
        (0, 0, 0, 0)
    );
    assert!(again.translated.borrow().is_empty() && again.embedded.borrow().is_empty());
    assert!(!report.has_errors());
    assert_eq!(snapshot(&dir), after_first);
}
