use std::fs;

use super::tests::{fx, name, pair, text};
use super::*;
use crate::shared::infra::db::root_key;

#[test]
fn duplicates_keep_the_oldest_and_renumber_a_group_of_nine_in_order() {
    let mut files: Vec<(String, String)> = (1..=9u32)
        .map(|d| {
            (
                name(d, 1, &format!("rec{d}")),
                text("SPAI-001", &format!("Rec{d}"), ""),
            )
        })
        .collect();
    files.push((name(10, 2, "other"), text("SPAI-002", "Other", "")));
    let fx = fx(&files);
    let planned = run_duplicates(&fx.ctx(true, false)).expect("dry");
    let r = run_duplicates(&fx.ctx(false, false)).expect("run");
    assert_eq!(r.moves.len(), 8);
    assert_eq!(planned.moves, r.moves, "the dry run shows the same list");
    for (i, m) in r.moves.iter().enumerate() {
        assert_eq!(
            m.old_file,
            name(
                u32::try_from(i).expect("small") + 2,
                1,
                &format!("rec{}", i + 2)
            )
        );
        assert_eq!(m.new_id, format!("SPAI-{:03}", i + 3));
    }
    assert!(
        fx.files().contains(&name(1, 1, "rec1")),
        "oldest keeps SPAI-001"
    );
    assert!(
        run_duplicates(&fx.ctx(false, false))
            .expect("again")
            .moves
            .is_empty()
    );
    assert_eq!(fx.index()["lastId"], "SPAI-010");
}

#[test]
fn dry_run_writes_nothing() {
    let fx = fx(&pair());
    let before = fx.snapshot();
    let one = run(&fx.ctx(true, false), &name(2, 1, "beta")).expect("dry");
    assert!(!one.renumbered);
    assert_eq!(one.moves[0].new_file, name(2, 3, "beta"));
    let all = run_duplicates(&fx.ctx(true, false)).expect("dry");
    assert_eq!(all.moves.len(), 1);
    assert_eq!(fx.snapshot(), before);
    let root = root_key(&fx.project.root);
    assert!(
        fx.db
            .record_texts(&root)
            .expect("texts")
            .contains_key(&name(2, 1, "beta"))
    );
}

#[test]
fn blocked_by_follows_only_when_unambiguous() {
    // 003 is unique and forced: the reference meant it. 001 is duplicated: ambiguous.
    let mut files = pair();
    files.push((
        name(4, 4, "ref"),
        text("SPAI-004", "Ref", "blocked_by: [SPAI-001, SPAI-002]\n"),
    ));
    let fx = fx(&files);
    let forced = run(&fx.ctx(false, true), &name(3, 2, "gamma")).expect("forced");
    assert!(forced.warnings.is_empty());
    assert!(
        fx.read(&name(4, 4, "ref"))
            .contains("blocked_by: [SPAI-001, SPAI-005]")
    );
    let dup = run(&fx.ctx(false, false), &name(2, 1, "beta")).expect("dup");
    assert_eq!(dup.warnings.len(), 1, "{:?}", dup.warnings);
    assert!(dup.warnings[0].contains("SPAI-001"));
    assert!(
        fx.read(&name(4, 4, "ref"))
            .contains("blocked_by: [SPAI-001, SPAI-005]")
    );
}

#[test]
fn index_version_and_unknown_keys_survive() {
    let fx = fx(&pair());
    let mut index = fx.index();
    index["version"] = 2.into();
    index["other"] = "keep".into();
    index["records"][2]["foreign"] = "row".into();
    fs::write(fx.dir().join(".index.json"), index.to_string()).expect("write");
    run(&fx.ctx(false, false), &name(2, 1, "beta")).expect("renumber");
    let after = fx.index();
    assert_eq!(after["version"], 2);
    assert_eq!(after["other"], "keep");
    let kept = after["records"]
        .as_array()
        .expect("rows")
        .iter()
        .filter(|r| r["foreign"] == "row")
        .count();
    assert_eq!(kept, 1, "the unknown key of an untouched row stays");
}
