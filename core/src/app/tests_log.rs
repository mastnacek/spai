//! `log`, `set --evidence` and `show` through the app layer, then `check` over the result:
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
    let add_inv = Invocation {
        text: ". Write the handoff".to_string(),
        force: true,
        ..inv.clone()
    };
    add_with(
        &add_inv,
        &env,
        Some(&FakeLlm::default()),
        "2026-11-20 10:00:00",
    )
    .expect("add");
    (t, env, inv)
}

fn do_log(inv: &Invocation, env: &Env, text: &str, source: Option<&str>) -> Result<(), u8> {
    let inv = Invocation {
        text: "SPAI-001".to_string(),
        note: Some(text.to_string()),
        source: source.map(str::to_string),
        ..inv.clone()
    };
    log_with(&inv, env, "2026-11-20 11:05:00")
        .map(|_| ())
        .map_err(|e| e.code())
}

fn do_set(inv: &Invocation, env: &Env, status: &str, evidence: Option<&str>) -> Result<(), u8> {
    let inv = Invocation {
        text: "SPAI-001".to_string(),
        status: Some(status.to_string()),
        evidence: evidence.map(str::to_string),
        source: Some("coder".to_string()),
        ..inv.clone()
    };
    set_with(&inv, env, "2026-11-20 12:00:00")
        .map(|_| ())
        .map_err(|e| e.code())
}

fn shown(inv: &Invocation, env: &Env) -> serde_json::Value {
    let inv = Invocation {
        text: "SPAI-001".to_string(),
        ..inv.clone()
    };
    serde_json::to_value(show(&inv, env).expect("show")).expect("json")
}

#[test]
fn log_then_show_json_parses_the_entries() {
    let (_t, env, inv) = setup();
    do_log(&inv, &env, "started\nsecond line", Some("coder")).expect("log");
    do_log(&inv, &env, "gate green", None).expect("log");
    let v = shown(&inv, &env);
    let log = v["log"].as_array().expect("log[]");
    assert_eq!(log.len(), 2);
    assert_eq!(
        log[0],
        serde_json::json!({"time": "2026-11-20 11:05", "source": "coder", "text": "started\nsecond line"})
    );
    assert_eq!(log[1]["source"], "spai");
    assert!(v["body"].as_str().is_some_and(|b| b.contains("## Log")));
    assert!(v["done_evidence"].is_null());
}

#[test]
fn set_done_with_evidence_writes_key_and_entry_and_other_status_is_usage() {
    let (_t, env, inv) = setup();
    assert_eq!(do_set(&inv, &env, "working", Some("abc123")), Err(2));
    assert_eq!(do_set(&inv, &env, "done", Some(" ")), Err(2));
    assert_eq!(
        shown(&inv, &env)["status"],
        "todo",
        "refusals write nothing"
    );
    do_set(&inv, &env, "done", Some("commit abc123, gate green")).expect("done");
    let v = shown(&inv, &env);
    assert_eq!(v["status"], "done");
    assert_eq!(v["done_evidence"], "commit abc123, gate green");
    assert_eq!(v["log"][0]["text"], "done: commit abc123, gate green");
    assert_eq!(v["log"][0]["source"], "coder");
    do_set(&inv, &env, "todo", None).expect("plain set still works");
}

#[test]
fn unknown_id_fails_with_code_1() {
    let (_t, env, inv) = setup();
    let bad = Invocation {
        text: "SPAI-099".to_string(),
        note: Some("x".to_string()),
        ..inv.clone()
    };
    assert_eq!(
        log_with(&bad, &env, "2026-11-20 11:05:00")
            .expect_err("id")
            .code(),
        1
    );
}

#[test]
fn check_finds_nothing_in_a_record_with_log_and_evidence() {
    let (_t, env, inv) = setup();
    do_log(&inv, &env, "note", None).expect("log");
    do_set(&inv, &env, "done", Some("gate")).expect("done");
    let report = check_with(&inv, &env, "2026-11-20 12:30:00").expect("check");
    let json = serde_json::to_value(&report).expect("json");
    let errors: Vec<_> = json["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|f| f["severity"] == "error")
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let body = fs::read_to_string(
        fs::read_dir(_t.path().join("docs/spai"))
            .expect("dir")
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "md"))
            .expect("md"),
    )
    .expect("read");
    assert!(body.contains("done_evidence: \"gate\""), "{body}");
}
