use std::fs;

use super::*;
use crate::shared::entries::testkit::{NEW, NEW_FILE, project};
use crate::shared::entries::testkit_deps::todo;
use crate::shared::infra::store::testdir::TestDir;

fn ids(r: &Report) -> Vec<&str> {
    r.entries.iter().map(|e| e.id.as_str()).collect()
}

fn set(p: &Project, n: u32, status: &str, blocked_by: &[&str]) {
    let (name, text) = todo(n, status, blocked_by);
    fs::write(p.spai_dir.join(name), text).expect("write");
}

#[test]
fn ready_hides_blocked_records_and_shows_them_when_the_blocker_is_resolved() {
    let t = TestDir::new();
    let files = [
        todo(1, "todo", &["SPAI-002"]),
        todo(2, "todo", &[]),
        todo(3, "waiting", &["SPAI-004"]),
        todo(4, "working", &[]),
        todo(5, "done", &[]),
    ];
    let mut all: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();
    all.push((NEW_FILE, NEW));
    let p = project(&t, "alpha", &all);
    let ready = || run(std::slice::from_ref(&p), false).expect("ready");

    let r = ready();
    assert_eq!(ids(&r), ["SPAI-002"]);
    assert!(r.warnings.is_empty());
    assert_eq!(r.entries[0].open_blockers, Some(Vec::new()));

    set(&p, 2, "done", &[]);
    assert_eq!(ids(&ready()), ["SPAI-001"]);
    set(&p, 2, "cancelled", &[]);
    assert_eq!(ids(&ready()), ["SPAI-001"]);
    set(&p, 4, "done", &[]);
    assert_eq!(ids(&ready()), ["SPAI-003", "SPAI-001"]);
}

#[test]
fn a_deleted_blocker_counts_as_resolved_with_a_warning() {
    let t = TestDir::new();
    let (name, text) = todo(1, "todo", &["SPAI-009"]);
    let p = project(&t, "alpha", &[(name.as_str(), text.as_str())]);
    let r = run(std::slice::from_ref(&p), false).expect("ready");
    assert_eq!(ids(&r), ["SPAI-001"]);
    assert_eq!(r.warnings.len(), 1);
    assert!(r.warnings[0].contains("SPAI-009"), "{:?}", r.warnings);
}
