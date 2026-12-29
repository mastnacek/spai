//! The Czech bodies phase and `--retranslate`.

use std::fs;

use super::tests::{MODEL, NOW, db, project, root, snapshot};
use super::*;
use crate::shared::capture::ORIGINAL_HEADING;
use crate::shared::infra::czech_body;
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::store::Backlog;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::model::{NoteType, Status};
use crate::shared::kernel::naming::file_name;
use crate::shared::kernel::record::{SpaiRecord, format_markdown};

const BODY: &str =
    ". Fix the index\n\n## Plán\n- [ ] one step\n\n## Log\n- 2026-11-20 10:00 (spai) logged";

fn put(t: &TestDir, id: &str, title: &str, title_cs: &str, body: &str) -> String {
    let mut r = SpaiRecord::new(id, title);
    r.kind = NoteType::Todo;
    r.status = Status::Todo;
    r.symbol = ".".to_string();
    r.timestamp = "2026-11-19 10:00:00".to_string();
    r.lang = Some("en".to_string());
    r.title_cs = Some(title_cs.to_string());
    r.body = body.to_string();
    let dir = t.path().join("docs/spai");
    fs::create_dir_all(&dir).expect("mkdir");
    let name = file_name("2026-11-19", id, title);
    fs::write(dir.join(&name), format_markdown(&r)).expect("write");
    name
}

fn go(t: &TestDir, db: &Db, llm: &FakeLlm, opts: Options) -> Report {
    run_with(&[project(t.path())], Some(db), Some(llm), MODEL, opts, NOW)
}

const REAL: Options = Options {
    dry_run: false,
    retranslate: false,
};

#[test]
fn reindex_makes_the_czech_body_once_and_keeps_it_while_the_text_is_unchanged() {
    let t = TestDir::new();
    let file = put(&t, "SPAI-001", "Fix the index", "Oprav index", BODY);
    let database = db(&t);
    let llm = FakeLlm::default();
    let report = go(&t, &database, &llm, REAL);
    assert_eq!(
        (
            report.totals.bodies_cs,
            report.totals.body_calls,
            report.totals.errors
        ),
        (1, 2, 0)
    );
    assert_eq!(llm.translated.borrow().as_slice(), ["Plán", "one step"]);
    let row = database
        .body_cs(&root(&t), &file)
        .expect("row")
        .expect("some");
    assert_eq!(row.text, "## cs(Plán)\n- [ ] cs(one step)");
    let again = FakeLlm::default();
    let report = go(&t, &database, &again, REAL);
    assert_eq!(
        (report.totals.bodies_cs, report.totals.bodies_to_translate),
        (0, 0)
    );
    assert!(
        again.translated.borrow().is_empty(),
        "no call for the same text"
    );
}

#[test]
fn an_edited_body_is_translated_again_on_the_next_run() {
    let t = TestDir::new();
    put(&t, "SPAI-001", "Fix the index", "Oprav index", BODY);
    let database = db(&t);
    go(&t, &database, &FakeLlm::default(), REAL);
    let dir = t.path().join("docs/spai");
    for e in fs::read_dir(&dir).expect("dir").flatten() {
        if e.file_name().to_string_lossy().ends_with(".md") {
            let text = fs::read_to_string(e.path()).expect("read");
            fs::write(e.path(), text.replace("one step", "two steps")).expect("edit");
        }
    }
    let llm = FakeLlm::default();
    let report = go(&t, &database, &llm, REAL);
    assert_eq!(report.totals.bodies_cs, 1);
    assert_eq!(llm.translated.borrow().as_slice(), ["Plán", "two steps"]);
}

#[test]
fn retranslate_dry_run_counts_and_writes_nothing() {
    let t = TestDir::new();
    let file = put(&t, "SPAI-001", "Fix the index", "stará", BODY);
    let database = db(&t);
    go(&t, &database, &FakeLlm::default(), REAL);
    let before = snapshot(&t.path().join("docs/spai"));
    let llm = FakeLlm::default();
    let opts = Options {
        dry_run: true,
        retranslate: true,
    };
    let report = run_with(
        &[project(t.path())],
        Some(&database),
        Some(&llm),
        MODEL,
        opts,
        NOW,
    );
    let t0 = &report.totals;
    assert_eq!(
        (t0.to_retranslate, t0.bodies_to_translate, t0.body_calls),
        (1, 1, 2)
    );
    assert_eq!((t0.retranslated, t0.bodies_cs), (0, 0));
    assert!(llm.translated.borrow().is_empty() && llm.embedded.borrow().is_empty());
    assert_eq!(snapshot(&t.path().join("docs/spai")), before);
    let row = database
        .body_cs(&root(&t), &file)
        .expect("row")
        .expect("some");
    assert_eq!(row.text, "## cs(Plán)\n- [ ] cs(one step)");
}

#[test]
fn retranslate_makes_titles_and_bodies_again_but_not_a_title_the_user_wrote() {
    let t = TestDir::new();
    let made = put(&t, "SPAI-001", "Fix the index", "stará", BODY);
    let own_body = format!("{BODY}\n\n{ORIGINAL_HEADING}\n\n. Oprav rejstřík");
    let own = put(&t, "SPAI-002", "Fix the rest", "Moje čeština", &own_body);
    let database = db(&t);
    go(&t, &database, &FakeLlm::default(), REAL);
    let llm = FakeLlm::default();
    let opts = Options {
        dry_run: false,
        retranslate: true,
    };
    let report = go(&t, &database, &llm, opts);
    assert_eq!(report.totals.errors, 0, "{:?}", report.projects[0].errors);
    assert_eq!(
        (report.totals.retranslated, report.totals.bodies_cs),
        (1, 2)
    );
    let dir = t.path().join("docs/spai");
    let made_text = fs::read_to_string(dir.join(&made)).expect("read");
    assert!(
        made_text.contains("title_cs: \"cs(Fix the index)\""),
        "{made_text}"
    );
    let own_text = fs::read_to_string(dir.join(&own)).expect("read");
    assert!(own_text.contains("Moje čeština") && !own_text.contains("cs(Fix the rest)"));
    let calls = llm.translated.borrow();
    assert!(calls.contains(&"Fix the index".to_string()), "{calls:?}");
    assert!(!calls.contains(&"Fix the rest".to_string()), "{calls:?}");
    let stored = Backlog::at(&dir).find("1").expect("find");
    let row = czech_body::lookup(&database, &root(&t), &stored)
        .expect("lookup")
        .expect("some");
    assert!(
        !row.stale && row.text.starts_with(". cs(Fix the index)"),
        "{}",
        row.text
    );
}
