//! `check` through the app layer: the project of the cwd, `--fix`, no database yet.

use std::fs;

use super::*;
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;

const BAD: &str = "---\ntype: Todo\ntitle: \"T1\"\ntimestamp: 2026-11-11 10:00:00\nstatus: todo\nspai_symbol: 'x'\narea: Notes\n---\n\n# SPAI-001: T1\n\nx T1\n\nbody\n";
const FILE: &str = "2026-11-11-SPAI-001-t1.md";

fn setup() -> (TestDir, Env, Invocation) {
    let t = TestDir::new();
    fs::create_dir_all(t.path().join(".git")).expect("git");
    fs::create_dir_all(t.path().join("docs/spai")).expect("dir");
    fs::write(t.path().join("docs/spai").join(FILE), BAD).expect("write");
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

#[test]
fn check_reports_errors_with_exit_code_4_and_fix_repairs_them() {
    let (t, env, inv) = setup();
    let now = "2026-11-20 12:00:00";
    let r = check_with(&inv, &env, now).expect("check");
    assert_eq!(r.exit_code(), 4);
    let codes: Vec<&str> = r.findings.iter().map(|f| f.code).collect();
    assert!(
        codes.contains(&"symbol-mismatch") && codes.contains(&"spai-line-prefix"),
        "{codes:?}"
    );
    assert!(codes.contains(&"index-missing"), "{codes:?}");
    assert!(!t.path().join("central").exists(), "no database is created");

    let fix = Invocation {
        fix: true,
        ..inv.clone()
    };
    let r = check_with(&fix, &env, now).expect("fix");
    assert_eq!((r.errors, r.exit_code()), (0, 0));
    let text = fs::read_to_string(t.path().join("docs/spai").join(FILE)).expect("read");
    assert!(
        text.contains("spai_symbol: '.'")
            && text.contains("\n. T1\n\nbody\n")
            && text.contains("area: Notes")
    );
    assert!(t.path().join("docs/spai/.index.json").is_file());
}

#[test]
fn check_outside_a_project_fails_with_code_1() {
    let t = TestDir::new();
    let inv = Invocation {
        cwd: t.path().to_path_buf(),
        ..Invocation::default()
    };
    let e = check_with(&inv, &Env::default(), "2026-11-20 12:00:00").expect_err("no project");
    assert_eq!(e.code(), 1);
}
