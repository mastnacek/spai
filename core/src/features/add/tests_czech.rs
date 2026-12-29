//! The Czech display copy of the body of a new record.

use super::tests::fx;
use super::*;
use crate::shared::infra::openrouter::fake::FakeLlm;

fn file_of(r: &Report) -> String {
    let path = r.path.clone().expect("path");
    path.rsplit('/').next().unwrap_or_default().to_string()
}

#[test]
fn add_makes_the_czech_body_when_it_is_online() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx
        .add(
            Some(&llm),
            "? Evaluate it @alpha\n\nDetails here.\n\n- [ ] first step",
        )
        .expect("add");
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let root = root_key(&fx.root("alpha"));
    let row = fx
        .db
        .body_cs(&root, &file_of(&r))
        .expect("db")
        .expect("a copy");
    assert_eq!(row.text, "cs(Details here.)\n\n- [ ] cs(first step)");
    assert!(llm.translated.borrow().iter().any(|t| t == "first step"));
}

#[test]
fn offline_add_writes_the_record_and_no_copy() {
    let fx = fx();
    let r = fx
        .add(None, "? Evaluate it @alpha\n\nDetails here.")
        .expect("add");
    assert!(r.written);
    let root = root_key(&fx.root("alpha"));
    assert_eq!(fx.db.body_cs(&root, &file_of(&r)).expect("db"), None);
}

#[test]
fn a_one_line_record_has_nothing_to_translate() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx.add(Some(&llm), "? Just a title @alpha").expect("add");
    let root = root_key(&fx.root("alpha"));
    assert_eq!(fx.db.body_cs(&root, &file_of(&r)).expect("db"), None);
}
