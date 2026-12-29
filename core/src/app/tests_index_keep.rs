//! An index another tool wrote (`version` 2, unknown keys) survives every write
//! command: add, set, log, dep, delete, check --fix and reindex.

use std::fs;

use serde_json::{Value, json};

use super::*;
use crate::features::reindex as reindex_slice;
use crate::shared::infra::db::Db;
use crate::shared::infra::openrouter::Llm;
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;

const NOW: &str = "2026-11-20 10:00:00";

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

fn add_one(inv: &Invocation, env: &Env, text: &str) {
    let inv = Invocation {
        text: text.to_string(),
        force: true,
        ..inv.clone()
    };
    add_with(&inv, env, Some(&FakeLlm::default()), NOW).expect("add");
}

fn index_path(t: &TestDir) -> std::path::PathBuf {
    t.path().join("docs/spai/.index.json")
}

fn index(t: &TestDir) -> Value {
    serde_json::from_str(&fs::read_to_string(index_path(t)).expect("read")).expect("json")
}

/// What another tool left in the index: version 2, a top-level key, a key on the first row.
fn foreign(t: &TestDir) {
    let mut v = index(t);
    v["version"] = json!(2);
    v["generator"] = json!("other-tool");
    v["records"][0]["custom"] = json!({"a": 1});
    fs::write(
        index_path(t),
        serde_json::to_string_pretty(&v).expect("json"),
    )
    .expect("write");
}

fn kept(t: &TestDir, step: &str) {
    let v = index(t);
    assert_eq!(v["version"], 2, "{step}: version");
    assert_eq!(v["generator"], "other-tool", "{step}: top-level key");
    let first = v["records"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["id"] == "SPAI-001"))
        .expect("first row");
    assert_eq!(first["custom"], json!({"a": 1}), "{step}: row key");
}

#[test]
fn every_write_command_keeps_the_index_version_and_unknown_keys() {
    let (t, env, inv) = setup();
    add_one(&inv, &env, ". First thing");
    assert_eq!(index(&t)["version"], 1, "a new index is version 1");
    foreign(&t);

    add_one(&inv, &env, ". Second thing");
    kept(&t, "add");
    let with_id = |id: &str| Invocation {
        text: id.to_string(),
        ..inv.clone()
    };
    let set = Invocation {
        status: Some("working".to_string()),
        ..with_id("SPAI-001")
    };
    set_with(&set, &env, NOW).expect("set");
    kept(&t, "set");
    let log = Invocation {
        note: Some("started".to_string()),
        ..with_id("SPAI-001")
    };
    log_with(&log, &env, NOW).expect("log");
    kept(&t, "log");
    let dep = Invocation {
        blocker: Some("SPAI-001".to_string()),
        ..with_id("SPAI-002")
    };
    dep_with(&dep, &env, NOW).expect("dep");
    kept(&t, "dep");

    let fix = Invocation {
        fix: true,
        ..inv.clone()
    };
    fs::write(
        index_path(&t),
        fs::read_to_string(index_path(&t))
            .expect("read")
            .replace("\"working\"", "\"todo\""),
    )
    .expect("stale");
    let report = check_with(&fix, &env, NOW).expect("check");
    assert!(report.fixed.iter().any(|f| f.code == "index-row-differs"));
    kept(&t, "check --fix");

    let project = crate::shared::infra::projects::project_at(t.path()).expect("project");
    let db = Db::open(&t.path().join("central/index.db")).expect("db");
    let llm = FakeLlm::default();
    reindex_slice::run(
        &[project],
        Some(&db),
        Some(&llm),
        llm.embedding_model(),
        false,
        NOW,
    );
    kept(&t, "reindex");

    delete_with(&with_id("SPAI-002"), &env, NOW).expect("delete");
    kept(&t, "delete");
}
