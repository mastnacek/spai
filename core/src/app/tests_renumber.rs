//! `renumber` through the app layer: a backlog with a duplicate id, a database in
//! a temp folder, then `check` is clean. No network.

use std::fs;

use super::*;
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;

const NOW: &str = "2026-11-20 12:00:00";

fn record(n: u32, title: &str) -> String {
    format!(
        "---\ntype: Todo\ntitle: \"{title}\"\ntimestamp: 2026-11-01 10:00:00\nstatus: todo\nspai_symbol: '.'\n---\n\n# SPAI-{n:03}: {title}\n\n. {title}\n"
    )
}

fn setup() -> (TestDir, Env, Invocation) {
    let t = TestDir::new();
    let dir = t.path().join("docs/spai");
    fs::create_dir_all(t.path().join(".git")).expect("git");
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("2026-11-01-SPAI-001-one.md"), record(1, "One")).expect("one");
    fs::write(dir.join("2026-11-02-SPAI-001-two.md"), record(1, "Two")).expect("two");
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

fn errors(inv: &Invocation, env: &Env) -> Vec<&'static str> {
    let report = check_with(inv, env, NOW).expect("check");
    report
        .findings
        .iter()
        .filter(|f| f.severity == crate::features::check::Severity::Error)
        .map(|f| f.code)
        .collect()
}

#[test]
fn check_points_to_renumber_and_is_clean_afterwards() {
    let (t, env, inv) = setup();
    let found = check_with(&inv, &env, NOW).expect("check");
    let dup = found
        .findings
        .iter()
        .find(|f| f.code == "duplicate-id")
        .expect("dup");
    assert_eq!(dup.fix, Some("spai renumber --duplicates"));
    let dry = Invocation {
        duplicates: true,
        dry_run: true,
        ..inv.clone()
    };
    let planned = renumber_with(&dry, &env, NOW).expect("dry");
    assert_eq!(planned.moves.len(), 1);
    assert!(
        errors(&inv, &env).contains(&"duplicate-id"),
        "dry run changed nothing"
    );
    let real = Invocation {
        duplicates: true,
        ..inv.clone()
    };
    let done = renumber_with(&real, &env, NOW).expect("run");
    assert_eq!(done.moves, planned.moves);
    assert!(errors(&inv, &env).is_empty());
    assert!(
        t.path()
            .join("docs/spai/2026-11-02-SPAI-002-two.md")
            .exists()
    );
}

#[test]
fn single_file_and_all_without_duplicates_are_checked() {
    let (_t, env, inv) = setup();
    let all = Invocation {
        all: true,
        ..inv.clone()
    };
    assert_eq!(renumber_with(&all, &env, NOW).expect_err("usage").code(), 2);
    let one = Invocation {
        text: "2026-11-01-SPAI-001-one.md".to_string(),
        ..inv
    };
    let done = renumber_with(&one, &env, NOW).expect("renumber");
    assert_eq!(done.moves[0].new_id, "SPAI-002");
}
