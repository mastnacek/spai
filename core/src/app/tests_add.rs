//! `add` and `similar` through the app layer: real paths, local time, no key.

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
        text: "Fix the index".to_string(),
        ..Invocation::default()
    };
    (t, env, inv)
}

#[test]
fn add_without_a_key_writes_in_local_time() {
    let (t, env, inv) = setup();
    let report = add(&inv, &env).expect("add");
    assert!(report.written);
    assert_eq!(report.pending, ["translate_cs", "embed"]);
    let dir = t.path().join("docs/spai");
    let index = fs::read_to_string(dir.join(".index.json")).expect("index");
    let value: serde_json::Value = serde_json::from_str(&index).expect("json");
    let stamp = |s: &str| {
        chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").expect("store format")
    };
    let local = chrono::Local::now().naive_local();
    let updated = value["lastUpdated"].as_str().expect("lastUpdated");
    let timestamp = value["records"][0]["timestamp"]
        .as_str()
        .expect("timestamp");
    for s in [updated, timestamp] {
        let drift = (local - stamp(s)).num_seconds().abs();
        assert!(drift < 30, "{s} is {drift} s from local time");
    }
    let text = fs::read_to_string(report.path.expect("path")).expect("file");
    assert!(text.contains(&format!("timestamp: {timestamp}")));
}

#[test]
fn similar_reads_but_never_writes() {
    let (t, env, inv) = setup();
    let llm = FakeLlm::default();
    add_with(&inv, &env, Some(&llm), "2026-11-20 10:00:00").expect("add");
    let before = fs::read_dir(t.path().join("docs/spai"))
        .expect("dir")
        .count();
    let found = similar_with(&inv, &env, Some(&llm), "2026-11-20 10:01:00").expect("similar");
    assert_eq!(found.duplicates.len(), 1);
    assert_eq!(
        fs::read_dir(t.path().join("docs/spai"))
            .expect("dir")
            .count(),
        before
    );
    let missing = Env {
        db: Some(t.path().join("nowhere/index.db")),
        ..Env::default()
    };
    let none = similar_with(&inv, &missing, Some(&llm), "2026-11-20 10:01:00").expect("no db");
    assert!(none.duplicates.is_empty());
    assert!(
        !t.path().join("nowhere").exists(),
        "similar never creates the database"
    );
}
