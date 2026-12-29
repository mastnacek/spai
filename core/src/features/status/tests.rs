use super::*;
use crate::shared::entries::testkit::{DONE, DONE_FILE, NEW, NEW_FILE, OLD, OLD_FILE, project};
use crate::shared::infra::store::testdir::TestDir;

fn pairs(c: &Counts) -> Vec<(&str, usize)> {
    c.by_status
        .iter()
        .map(|s| (s.status.as_str(), s.count))
        .collect()
}

#[test]
fn counts_by_status_in_a_fixed_order_with_plan_steps() {
    let t = TestDir::new();
    let p = project(
        &t,
        "alpha",
        &[(OLD_FILE, OLD), (NEW_FILE, NEW), (DONE_FILE, DONE)],
    );
    let r = run(&[p], false);
    assert_eq!(r.projects.len(), 1);
    let c = &r.projects[0];
    assert_eq!((c.name.as_str(), c.total), ("alpha", 3));
    assert_eq!(pairs(c), [("todo", 1), ("done", 1), ("idea", 1)]);
    assert_eq!(c.steps, Some(Steps { done: 1, total: 2 }));
    assert_eq!(r.total.total, 3);
}

#[test]
fn all_counts_per_project_and_overall() {
    let t = TestDir::new();
    let a = project(&t, "alpha", &[(OLD_FILE, OLD), (DONE_FILE, DONE)]);
    let b = project(&t, "beta", &[(NEW_FILE, NEW)]);
    let r = run(&[a, b], true);
    assert!(r.all);
    let totals: Vec<(&str, usize)> = r
        .projects
        .iter()
        .map(|c| (c.name.as_str(), c.total))
        .collect();
    assert_eq!(totals, [("alpha", 2), ("beta", 1)]);
    assert_eq!(pairs(&r.total), [("todo", 1), ("done", 1), ("idea", 1)]);
    let v = serde_json::to_value(&r).expect("json");
    assert_eq!(v["total"]["total"], 3);
    assert_eq!(v["projects"][1]["by_status"][0]["status"], "idea");
    assert!(v["projects"][1]["steps"].is_null());
}

#[test]
fn an_empty_backlog_counts_nothing() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[]);
    let r = run(&[p], false);
    assert_eq!((r.total.total, r.total.by_status.len()), (0, 0));
}
