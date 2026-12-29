use super::*;
use crate::shared::entries::testkit::{NEW, NEW_FILE, OLD, OLD_FILE, project};
use crate::shared::infra::store::testdir::TestDir;

#[test]
fn entries_are_newest_first_with_project_path_and_steps() {
    let t = TestDir::new();
    let p = project(
        &t,
        "alpha",
        &[(OLD_FILE, OLD), (NEW_FILE, NEW), ("bad.md", "")],
    );
    let (entries, warnings) = load(&[p]);
    assert!(warnings.is_empty(), "{warnings:?}");
    let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids[..2], ["SPAI-002", "SPAI-001"]);
    let old = entries.iter().find(|e| e.id == "SPAI-001").expect("old");
    assert_eq!(old.steps, Some(Steps { done: 1, total: 2 }));
    assert_eq!(
        (old.tags.join(","), old.shown()),
        ("a,b".to_string(), "Old one")
    );
    assert!(
        !old.path.contains('\\')
            && old
                .path
                .ends_with("/docs/spai/2026-11-01-SPAI-001-old-one.md")
    );
    assert!(!old.project_path.contains('\\'));
    let new = &entries[0];
    assert_eq!((new.shown(), new.steps), ("Nová", None));
}
