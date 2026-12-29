use std::path::PathBuf;

use super::*;
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::record::SpaiRecord;

const ROOT: &str = "C:/p/demo";
const BODY: &str = ". Ship it @api\n\n## Plán\n- [x] done one\n- [ ] open two\n\n```\nspai check\n```\n\n## Log\n- 2026-11-20 10:00 (spai) first entry\n\n## Původní znění\n\n. Dodat věc";

fn stored(body: &str) -> Stored {
    let mut r = SpaiRecord::new("SPAI-001", "Ship it");
    r.title_cs = Some("Poslat to".to_string());
    r.body = body.to_string();
    Stored {
        path: PathBuf::new(),
        file_name: "2026-11-20-SPAI-001-ship-it.md".to_string(),
        record: r,
    }
}

fn open(t: &TestDir) -> Db {
    Db::open(&t.path().join("index.db")).expect("open")
}

#[test]
fn a_rejected_unit_stays_english_and_the_rest_is_translated() {
    let t = TestDir::new();
    let db = open(&t);
    let llm = FakeLlm {
        reject_on: Some("open two".to_string()),
        ..FakeLlm::default()
    };
    let s = stored(BODY);
    let done = refresh_report(&db, &llm, ROOT, &s, false).expect("refresh");
    assert_eq!(done.calls, 3);
    assert_eq!(done.english, ["open two"]);
    let czech = lookup(&db, ROOT, &s).expect("lookup").expect("some");
    assert!(
        czech
            .text
            .contains("## cs(Plán)\n- [x] cs(done one)\n- [ ] open two\n"),
        "{}",
        czech.text
    );
    // a real failure still drops the whole body
    let bad = FakeLlm {
        fail_on: Some("done one".to_string()),
        ..FakeLlm::default()
    };
    assert!(refresh_report(&db, &bad, ROOT, &s, true).is_err());
}

#[test]
fn only_the_text_is_translated_and_the_rest_comes_back_as_it_was() {
    let t = TestDir::new();
    let (db, llm, s) = (open(&t), FakeLlm::default(), stored(BODY));
    assert_eq!(refresh(&db, &llm, ROOT, &s, false), Ok(3));
    assert_eq!(
        llm.translated.borrow().as_slice(),
        ["Plán", "done one", "open two"],
        "no SPAI line, no Log, no original, no code"
    );
    let czech = lookup(&db, ROOT, &s).expect("lookup").expect("some");
    assert!(!czech.stale);
    assert_eq!(
        czech.text,
        ". Poslat to @api\n\n## cs(Plán)\n- [x] cs(done one)\n- [ ] cs(open two)\n\n```\nspai check\n```\n\n\
         ## Log\n- 2026-11-20 10:00 (spai) first entry\n\n## Původní znění\n\n. Dodat věc"
    );
}

#[test]
fn the_same_text_is_not_translated_again_and_a_log_entry_changes_nothing() {
    let t = TestDir::new();
    let (db, llm, s) = (open(&t), FakeLlm::default(), stored(BODY));
    refresh(&db, &llm, ROOT, &s, false).expect("first");
    let logged = stored(&BODY.replace("first entry", "second entry"));
    assert_eq!(refresh(&db, &llm, ROOT, &logged, false), Ok(0));
    assert_eq!(llm.translated.borrow().len(), 3, "no new call");
    let czech = lookup(&db, ROOT, &logged).expect("lookup").expect("some");
    assert!(!czech.stale);
    assert!(czech.text.contains("second entry"), "{}", czech.text);
}

#[test]
fn an_edited_text_makes_the_copy_stale_until_it_is_refreshed() {
    let t = TestDir::new();
    let (db, llm, s) = (open(&t), FakeLlm::default(), stored(BODY));
    refresh(&db, &llm, ROOT, &s, false).expect("first");
    let edited = stored(&BODY.replace("open two", "open three"));
    let stale = lookup(&db, ROOT, &edited).expect("lookup").expect("some");
    assert!(stale.stale);
    assert_eq!(refresh(&db, &llm, ROOT, &edited, false), Ok(3));
    let fresh = lookup(&db, ROOT, &edited).expect("lookup").expect("some");
    assert!(!fresh.stale && fresh.text.contains("cs(open three)"));
}

#[test]
fn force_translates_again_and_a_failure_leaves_the_copy_alone() {
    let t = TestDir::new();
    let (db, llm, s) = (open(&t), FakeLlm::default(), stored(BODY));
    refresh(&db, &llm, ROOT, &s, false).expect("first");
    assert_eq!(refresh(&db, &llm, ROOT, &s, true), Ok(3));
    assert_eq!(llm.translated.borrow().len(), 6);
    let bad = FakeLlm {
        fail_on: Some("open".to_string()),
        ..FakeLlm::default()
    };
    let other = stored(&BODY.replace("done one", "done two"));
    assert!(refresh(&db, &bad, ROOT, &other, false).is_err());
    let kept = lookup(&db, ROOT, &s).expect("lookup").expect("some");
    assert!(kept.text.contains("cs(done one)") && !kept.stale);
}

#[test]
fn a_body_without_text_has_no_copy() {
    let t = TestDir::new();
    let (db, llm, s) = (
        open(&t),
        FakeLlm::default(),
        stored(". Ship it\n\n## Log\n- x"),
    );
    assert!(plan(&s.record.body).is_none());
    assert_eq!(refresh(&db, &llm, ROOT, &s, false), Ok(0));
    assert!(llm.translated.borrow().is_empty());
    assert_eq!(lookup(&db, ROOT, &s), Ok(None));
}

#[test]
fn a_copy_never_made_is_none() {
    let t = TestDir::new();
    let db = open(&t);
    assert_eq!(lookup(&db, ROOT, &stored(BODY)), Ok(None));
}
