//! The reading and changing commands through the app layer: one backlog made
//! by `add`, a database in a temp folder, a fake client, no network.

use std::fs;

use super::*;
use crate::shared::capture::Check;
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;

const T1: &str = "2026-11-20 10:00:00";
const T2: &str = "2026-11-20 11:00:00";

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
    let llm = FakeLlm::default();
    for (text, now) in [
        (". Fix the index :bug:\n\n## Plán\n- [x] a\n- [ ] b", T1),
        ("? Deploy the server", T2),
    ] {
        let add_inv = Invocation {
            text: text.to_string(),
            ..inv.clone()
        };
        add_with(&add_inv, &env, Some(&llm), now).expect("add");
    }
    (t, env, inv)
}

#[test]
fn list_show_status_read_the_backlog_of_the_cwd() {
    let (_t, env, inv) = setup();
    let all = list(&inv, &env).expect("list");
    let ids: Vec<&str> = all.entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["SPAI-002", "SPAI-001"]);
    let todo = Invocation {
        status: Some(".".into()),
        tag: Some("bug".into()),
        ..inv.clone()
    };
    assert_eq!(list(&todo, &env).expect("filtered").entries.len(), 1);
    let bad = Invocation {
        status: Some("finished".into()),
        ..inv.clone()
    };
    assert_eq!(list(&bad, &env).expect_err("status").code(), 2);

    let one = Invocation {
        text: "spai-1".into(),
        ..inv.clone()
    };
    let shown = show(&one, &env).expect("show");
    assert_eq!(
        (shown.entry.id.as_str(), shown.entry.shown()),
        ("SPAI-001", "cs(Fix the index)")
    );
    assert!(shown.body.contains("- [x] a"));
    let missing = Invocation {
        text: "SPAI-042".into(),
        ..inv.clone()
    };
    assert_eq!(show(&missing, &env).expect_err("missing").code(), 1);

    let counts = status(&inv, &env).expect("status");
    assert_eq!(counts.total.total, 2);
    assert_eq!(counts.total.steps.map(|s| (s.done, s.total)), Some((1, 2)));
}

#[test]
fn set_then_search_find_the_changed_record() {
    let (t, env, inv) = setup();
    let set_inv = Invocation {
        text: "1".into(),
        status: Some("done".into()),
        ..inv.clone()
    };
    let r = set_with(&set_inv, &env, "2026-11-20 12:00:00").expect("set");
    assert!(r.changed && r.warnings.is_empty());
    let done = Invocation {
        status: Some("x".into()),
        ..inv.clone()
    };
    assert_eq!(list(&done, &env).expect("done").entries.len(), 1);

    let llm = FakeLlm::default();
    let q = Invocation {
        text: "fix index".into(),
        ..inv.clone()
    };
    let found = search_with(&q, &env, Some(&llm)).expect("search");
    assert_eq!(found.check, Check::Vector);
    assert_eq!(
        (
            found.results[0].id.as_str(),
            found.results[0].status.as_str()
        ),
        ("SPAI-001", "done")
    );
    assert!(!found.results[0].path.contains('\\'));
    let offline = search_with(&q, &env, None).expect("offline");
    assert_eq!((offline.check, offline.results.len()), (Check::Text, 1));
    assert!(!offline.warnings.is_empty());

    let other = Invocation {
        project: Some(t.path().join("elsewhere")),
        ..q
    };
    assert!(
        search_with(&other, &env, Some(&llm))
            .expect("other")
            .results
            .is_empty()
    );
    let index = fs::read_to_string(t.path().join("docs/spai/.index.json")).expect("index");
    assert!(index.contains("\"lastUpdated\": \"2026-11-20 12:00:00\""));
}

#[test]
fn delete_keeps_the_id_from_coming_back() {
    let (_t, env, inv) = setup();
    let del = |text: &str, dry_run: bool| {
        let d = Invocation {
            text: text.into(),
            dry_run,
            ..inv.clone()
        };
        delete_with(&d, &env, "2026-11-20 13:00:00")
    };
    let dry = del("2", true).expect("dry");
    assert!(
        !dry.deleted && dry.path.ends_with("-SPAI-002-deploy-the-server.md"),
        "{}",
        dry.path
    );
    assert_eq!(list(&inv, &env).expect("list").entries.len(), 2);

    let gone = del("SPAI-002", false).expect("delete");
    assert!(gone.deleted && gone.warnings.is_empty());
    assert_eq!(list(&inv, &env).expect("list").entries.len(), 1);
    assert_eq!(del("2", false).expect_err("again").code(), 1);

    let llm = FakeLlm::default();
    let add_inv = Invocation {
        text: "? Another idea".to_string(),
        ..inv.clone()
    };
    let added = add_with(&add_inv, &env, Some(&llm), "2026-11-20 14:00:00").expect("add");
    assert_eq!(added.id.as_deref(), Some("SPAI-003"));
}

#[test]
fn search_without_a_database_is_empty_and_creates_none() {
    let t = TestDir::new();
    let env = Env {
        db: Some(t.path().join("nowhere/index.db")),
        ..Env::default()
    };
    let inv = Invocation {
        cwd: t.path().to_path_buf(),
        text: "index".into(),
        ..Invocation::default()
    };
    let r = search_with(&inv, &env, None).expect("search");
    assert!(r.results.is_empty() && !r.warnings.is_empty());
    assert!(!t.path().join("nowhere").exists());
}
