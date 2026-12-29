use super::*;
use crate::shared::entries::testkit::{DONE, DONE_FILE, NEW, NEW_FILE, OLD, OLD_FILE, project};
use crate::shared::infra::store::testdir::TestDir;

fn ids(r: &Report) -> Vec<&str> {
    r.entries.iter().map(|e| e.id.as_str()).collect()
}

#[test]
fn lists_newest_first_and_filters_by_status_name_symbol_and_tag() {
    let t = TestDir::new();
    let p = project(
        &t,
        "alpha",
        &[(OLD_FILE, OLD), (NEW_FILE, NEW), (DONE_FILE, DONE)],
    );
    let ps = [p];
    let all = run(&ps, false, None, None).expect("list");
    assert_eq!(ids(&all), ["SPAI-002", "SPAI-003", "SPAI-001"]);
    assert!(!all.all);
    for status in ["done", "DONE", "x"] {
        let r = run(&ps, false, Some(status), None).expect("status");
        assert_eq!(ids(&r), ["SPAI-003"], "{status}");
    }
    assert_eq!(
        ids(&run(&ps, false, Some("?"), None).expect("idea")),
        ["SPAI-002"]
    );
    let tagged = run(&ps, false, None, Some("B")).expect("tag");
    assert_eq!(ids(&tagged), ["SPAI-003", "SPAI-001"]);
    let both = run(&ps, false, Some("todo"), Some("b")).expect("both");
    assert_eq!(ids(&both), ["SPAI-001"]);
    assert_eq!(
        both.entries[0].steps.map(|s| (s.done, s.total)),
        Some((1, 2))
    );
    assert_eq!(all.entries[0].shown(), "Nová", "Czech title first");
    assert!(
        run(&ps, false, None, Some("nope"))
            .expect("none")
            .entries
            .is_empty()
    );
}

#[test]
fn all_lists_every_project_and_an_unknown_status_is_a_usage_error() {
    let t = TestDir::new();
    let a = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let b = project(&t, "beta", &[(NEW_FILE, NEW)]);
    let r = run(&[a.clone(), b], true, None, None).expect("all");
    assert!(r.all);
    let names: Vec<&str> = r.entries.iter().map(|e| e.project.as_str()).collect();
    assert_eq!(names, ["beta", "alpha"]);
    let e = run(&[a], false, Some("finished"), None).expect_err("bad status");
    assert_eq!(e.code(), 2);
    assert!(e.to_string().contains("finished"), "{e}");
}

#[test]
fn json_has_the_fields_of_a_record() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let v = serde_json::to_value(run(&[p], false, None, None).expect("list")).expect("json");
    let e = &v["entries"][0];
    assert_eq!(e["id"], "SPAI-001");
    assert_eq!(e["status"], "todo");
    assert_eq!(e["type"], "Todo");
    assert_eq!(e["priority"], "high");
    assert_eq!(e["steps"]["total"], 2);
    assert_eq!(e["project"], "alpha");
    assert!(v.get("warnings").is_none());
}
