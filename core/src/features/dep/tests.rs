use std::fs;

use super::*;
use crate::shared::entries::testkit::project;
use crate::shared::entries::testkit_deps::todo;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::index::Index;
use crate::shared::kernel::record::parse_markdown;

const NOW: &str = "2026-11-20 12:00:00";

struct Fx {
    _t: TestDir,
    project: Project,
    names: Vec<String>,
}

/// Todos 1..=n (status given per record) with the given blockers.
fn fx(records: &[(&str, &[&str])]) -> Fx {
    let t = TestDir::new();
    let files: Vec<(String, String)> = records
        .iter()
        .enumerate()
        .map(|(i, (status, b))| todo(u32::try_from(i + 1).expect("n"), status, b))
        .collect();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();
    let project = project(&t, "alpha", &refs);
    let names = files.into_iter().map(|(n, _)| n).collect();
    Fx {
        _t: t,
        project,
        names,
    }
}

impl Fx {
    fn dep(&self, id: &str, blocker: &str, remove: bool) -> Result<Report, CmdError> {
        let ctx = Ctx {
            project: &self.project,
            now: NOW,
            remove,
        };
        run(&ctx, id, blocker)
    }

    fn text(&self, n: usize) -> String {
        fs::read_to_string(self.project.spai_dir.join(&self.names[n - 1])).expect("file")
    }

    fn index(&self) -> Index {
        let text = fs::read_to_string(self.project.spai_dir.join(".index.json")).expect("index");
        Index::from_json(&text).expect("json")
    }
}

#[test]
fn adds_and_removes_a_blocker_and_keeps_the_rest_of_the_file() {
    let fx = fx(&[("todo", &[]), ("todo", &[])]);
    let before = fx.text(1);
    let r = fx.dep("1", "spai-2", false).expect("add");
    assert!(r.changed);
    assert_eq!(r.action, "add");
    assert_eq!(r.blocker, "SPAI-002");
    assert_eq!(r.entry.blocked_by, ["SPAI-002"]);
    assert_eq!(r.entry.open_blockers, Some(vec!["SPAI-002".to_string()]));
    let after = fx.text(1);
    assert!(after.contains("blocked_by: [SPAI-002]\n"));
    assert!(after.contains("area: Notes\n"));
    assert!(after.ends_with("\n. T1\n\nbody 1\n"));
    assert_eq!(parse_markdown(&after).blocked_by, ["SPAI-002"]);
    assert_eq!(fx.index().records[0].blocked_by, ["SPAI-002"]);
    assert!(fx.index().records[1].blocked_by.is_empty());

    let r = fx.dep("SPAI-001", "2", true).expect("remove");
    assert!(r.changed);
    assert_eq!(r.action, "remove");
    assert!(r.entry.blocked_by.is_empty());
    assert_eq!(fx.text(1), before);
    assert!(fx.index().records[0].blocked_by.is_empty());
}

#[test]
fn repeating_a_change_writes_nothing() {
    let fx = fx(&[("todo", &["SPAI-002"]), ("todo", &[])]);
    let before = fx.text(1);
    let r = fx.dep("1", "2", false).expect("again");
    assert!(!r.changed);
    assert_eq!(r.blocker, "SPAI-002");
    let r = fx.dep("2", "1", true).expect("not there");
    assert!(!r.changed);
    assert_eq!(fx.text(1), before);
}

#[test]
fn a_done_blocker_is_not_open() {
    let fx = fx(&[("todo", &[]), ("done", &[]), ("cancelled", &[])]);
    fx.dep("1", "2", false).expect("done");
    let r = fx.dep("1", "3", false).expect("cancelled");
    assert_eq!(r.entry.blocked_by, ["SPAI-002", "SPAI-003"]);
    assert_eq!(r.entry.open_blockers, Some(Vec::new()));
}

#[test]
fn self_dependency_and_cycles_are_refused_and_nothing_is_written() {
    let fx = fx(&[("todo", &[]), ("todo", &[]), ("todo", &[])]);
    let e = fx.dep("1", "1", false).expect_err("self");
    assert_eq!(e.code(), 2);
    fx.dep("1", "2", false).expect("1 after 2");
    let before = fx.text(2);
    let e = fx.dep("2", "1", false).expect_err("a-b-a");
    assert_eq!(e.code(), 2);
    assert!(e.to_string().contains("cyklus"), "{e}");
    assert_eq!(fx.text(2), before);
    fx.dep("2", "3", false).expect("2 after 3");
    let before = fx.text(3);
    let e = fx.dep("3", "1", false).expect_err("longer cycle");
    assert_eq!(e.code(), 2);
    assert_eq!(fx.text(3), before);
    assert!(
        fx.index()
            .records
            .iter()
            .all(|r| r.id != "SPAI-003" || r.blocked_by.is_empty())
    );
}

#[test]
fn unknown_ids_fail_and_a_dangling_blocker_can_be_removed() {
    let fx = fx(&[("todo", &["SPAI-009"]), ("todo", &[])]);
    assert_eq!(fx.dep("7", "1", false).expect_err("record").code(), 1);
    assert_eq!(fx.dep("1", "7", false).expect_err("blocker").code(), 1);
    assert_eq!(fx.dep("1", "abc", false).expect_err("syntax").code(), 2);
    let before = fx.text(2);
    let r = fx.dep("1", "9", true).expect("dangling");
    assert!(r.changed);
    assert!(r.entry.blocked_by.is_empty());
    assert_eq!(fx.text(2), before);
}
