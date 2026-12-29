//! `add --after`, `dep`, `ready`, `list` and `show` through the app layer:
//! a backlog made by `add`, a database in a temp folder, a fake client, no network.

use std::fs;

use super::*;
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;

fn setup() -> (TestDir, Env, Invocation) {
    let t = TestDir::new();
    fs::create_dir_all(t.path().join(".git")).expect("git");
    let env = Env {
        db: Some(t.path().join("central/index.db")),
        ..Env::default()
    };
    let inv = Invocation {
        cwd: t.path().to_path_buf(),
        ..Invocation::default()
    };
    (t, env, inv)
}

fn add(inv: &Invocation, env: &Env, text: &str, after: Option<&str>) -> Result<String, String> {
    let inv = Invocation {
        text: text.to_string(),
        after: after.map(str::to_string),
        force: true,
        ..inv.clone()
    };
    add_with(&inv, env, Some(&FakeLlm::default()), "2026-11-20 10:00:00")
        .map(|r| r.id.expect("id"))
        .map_err(|e| format!("{}:{e}", e.code()))
}

fn dep(inv: &Invocation, env: &Env, id: &str, blocker: &str, remove: bool) -> Result<(), u8> {
    let inv = Invocation {
        text: id.to_string(),
        blocker: Some(blocker.to_string()),
        remove,
        ..inv.clone()
    };
    dep_with(&inv, env, "2026-11-20 11:00:00")
        .map(|_| ())
        .map_err(|e| e.code())
}

fn set_status(inv: &Invocation, env: &Env, id: &str, status: &str) {
    let inv = Invocation {
        text: id.to_string(),
        status: Some(status.to_string()),
        ..inv.clone()
    };
    set_with(&inv, env, "2026-11-20 12:00:00").expect("set");
}

fn ready_ids(inv: &Invocation, env: &Env) -> Vec<String> {
    let r = ready(inv, env).expect("ready");
    r.entries.into_iter().map(|e| e.id).collect()
}

#[test]
fn add_dep_ready_set_done_and_cycle() {
    let (_t, env, inv) = setup();
    let a = add(&inv, &env, ". Alpha task", None).expect("a");
    let b = add(&inv, &env, ". Beta task", None).expect("b");
    let c = add(&inv, &env, ". Gamma task", Some(&a)).expect("c after a");
    assert_eq!(
        (a.as_str(), b.as_str(), c.as_str()),
        ("SPAI-001", "SPAI-002", "SPAI-003")
    );
    assert_eq!(ready_ids(&inv, &env), ["SPAI-002", "SPAI-001"]);

    dep(&inv, &env, &b, &a, false).expect("b after a");
    assert_eq!(ready_ids(&inv, &env), ["SPAI-001"]);
    assert_eq!(dep(&inv, &env, &a, &c, false), Err(2), "a-c-a is a cycle");
    assert_eq!(dep(&inv, &env, &a, &b, false), Err(2), "a-b-a is a cycle");
    assert_eq!(dep(&inv, &env, &a, "SPAI-099", false), Err(1));

    let show_c = Invocation {
        text: c.clone(),
        ..inv.clone()
    };
    let shown = show(&show_c, &env).expect("show");
    assert_eq!(shown.entry.blocked_by, ["SPAI-001"]);
    assert_eq!(
        shown.entry.open_blockers,
        Some(vec!["SPAI-001".to_string()])
    );

    set_status(&inv, &env, &a, "done");
    assert_eq!(ready_ids(&inv, &env), ["SPAI-003", "SPAI-002"]);
    let listed = list(&inv, &env).expect("list");
    assert!(
        listed
            .entries
            .iter()
            .all(|e| e.open_blockers == Some(Vec::new()))
    );
    let json = serde_json::to_value(&listed.entries[0]).expect("json");
    assert!(json.get("blocked_by").is_some() && json.get("open_blockers").is_some());

    dep(&inv, &env, &b, &a, true).expect("remove");
    let again = show(
        &Invocation {
            text: b,
            ..inv.clone()
        },
        &env,
    )
    .expect("show");
    assert!(again.entry.blocked_by.is_empty());
}

#[test]
fn add_after_refuses_unknown_and_bad_ids_before_writing() {
    let (_t, env, inv) = setup();
    let a = add(&inv, &env, ". Alpha task", None).expect("a");
    assert!(
        add(&inv, &env, ". Beta task", Some("SPAI-042"))
            .expect_err("unknown")
            .starts_with("1:")
    );
    assert!(
        add(&inv, &env, ". Beta task", Some("abc"))
            .expect_err("syntax")
            .starts_with("2:")
    );
    assert_eq!(list(&inv, &env).expect("list").entries.len(), 1);
    let two = add(&inv, &env, ". Beta task", Some(&format!("{a}, 1"))).expect("two");
    let shown = show(
        &Invocation {
            text: two,
            ..inv.clone()
        },
        &env,
    )
    .expect("show");
    assert_eq!(shown.entry.blocked_by, ["SPAI-001"], "duplicates collapse");
}
