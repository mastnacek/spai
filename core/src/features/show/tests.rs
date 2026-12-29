use super::*;
use crate::shared::entries::testkit::{OLD, OLD_FILE, project};
use crate::shared::infra::store::testdir::TestDir;

#[test]
fn id_forms_find_the_same_record_with_its_body_unchanged() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    for id in ["SPAI-001", "spai-1", "1", "001"] {
        let r = run(&p, id, None).expect(id);
        assert_eq!(r.entry.id, "SPAI-001");
        assert_eq!(r.entry.shown(), "Old one");
        assert_eq!(r.entry.status, "todo");
        assert_eq!(r.entry.priority.as_deref(), Some("high"));
        assert_eq!(
            r.body, ". Old one !high :a:b:\n\n## Plán\n- [x] one\n- [ ] two",
            "the plan keeps its checkmarks"
        );
    }
}

#[test]
fn unknown_id_fails_with_code_1_and_a_bad_id_is_usage() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let e = run(&p, "SPAI-099", None).expect_err("missing");
    assert_eq!(e.code(), 1);
    assert!(e.to_string().contains("SPAI-099"), "{e}");
    assert_eq!(run(&p, "abc", None).expect_err("bad").code(), 2);
}

#[test]
fn json_holds_every_field_and_the_body() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let v = serde_json::to_value(run(&p, "1", None).expect("show")).expect("json");
    for key in [
        "project",
        "project_path",
        "id",
        "file",
        "path",
        "status",
        "symbol",
        "type",
        "title",
        "tags",
        "priority",
        "timestamp",
        "steps",
        "body",
        "body_cs",
        "body_cs_stale",
    ] {
        assert!(v.get(key).is_some(), "{key} in {v}");
    }
    assert!(v["body"].as_str().is_some_and(|b| b.contains("- [x] one")));
}
