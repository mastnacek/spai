//! Default project through the app layer: monorepo plugin and linked worktree.

use std::fs;

use super::*;
use crate::shared::infra::projects::testgit::{repo_with_worktree, same};
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;

fn env(t: &TestDir) -> Env {
    Env {
        db: Some(t.path().join("central/index.db")),
        ..Env::default()
    }
}

fn inv(cwd: &std::path::Path) -> Invocation {
    Invocation {
        cwd: cwd.to_path_buf(),
        text: "Fix the index".to_string(),
        ..Invocation::default()
    }
}

#[test]
fn add_in_a_plugin_folder_writes_to_the_plugin_backlog() {
    let t = TestDir::new();
    fs::create_dir_all(t.path().join(".git")).expect("mkdir");
    fs::create_dir_all(t.path().join("plugin/docs/spai")).expect("mkdir");
    fs::create_dir_all(t.path().join("plugin/src")).expect("mkdir");
    let report = add(&inv(&t.path().join("plugin/src")), &env(&t)).expect("add");
    assert_eq!(report.project, "plugin");
    assert!(
        report.project_path.ends_with("/plugin"),
        "{}",
        report.project_path
    );
    assert!(!t.path().join("docs").exists());
    assert!(
        fs::read_dir(t.path().join("plugin/docs/spai"))
            .expect("dir")
            .count()
            > 0
    );
}

#[test]
fn add_in_a_worktree_writes_to_the_main_repo_and_never_to_the_worktree() {
    let t = TestDir::new();
    let (main, wt) = (t.path().join("main"), t.path().join("main-task"));
    repo_with_worktree(&main, &wt);
    fs::create_dir_all(wt.join("docs/spai")).expect("mkdir");
    let report = add(&inv(&wt), &env(&t)).expect("add");
    let written = std::path::PathBuf::from(report.path.expect("path"));
    assert!(
        same(written.parent().expect("dir"), &main.join("docs/spai")),
        "{written:?}"
    );
    assert!(same(std::path::Path::new(&report.project_path), &main));
    assert_eq!(fs::read_dir(wt.join("docs/spai")).expect("dir").count(), 0);
}

#[test]
fn add_with_project_given_as_a_worktree_maps_to_the_main_repo() {
    let t = TestDir::new();
    let (main, wt) = (t.path().join("main"), t.path().join("main-task"));
    repo_with_worktree(&main, &wt);
    let mut call = inv(t.path());
    call.project = Some(wt.clone());
    let report = add(&call, &env(&t)).expect("add");
    assert!(same(std::path::Path::new(&report.project_path), &main));
    assert!(main.join("docs/spai").is_dir());
    assert!(!wt.join("docs").exists());
}

#[test]
fn read_commands_in_a_worktree_use_the_main_backlog_or_say_there_is_none() {
    let t = TestDir::new();
    let (main, wt) = (t.path().join("main"), t.path().join("main-task"));
    repo_with_worktree(&main, &wt);
    fs::create_dir_all(wt.join("docs/spai")).expect("mkdir");
    let e = list(&inv(&wt), &env(&t)).expect_err("no backlog in main");
    assert!(e.to_string().contains("projekt nemá backlog"), "{e}");
    assert!(e.to_string().contains("main"), "{e}");
    add(&inv(&wt), &env(&t)).expect("add");
    let listed = list(&inv(&wt), &env(&t)).expect("list");
    assert_eq!(listed.entries.len(), 1);
    let scope = listed.project.expect("header");
    assert_eq!(scope.name, "main");
    assert!(same(std::path::Path::new(&scope.path), &main));
    assert!(
        status(&inv(&wt), &env(&t)).expect("status").projects[0]
            .path
            .ends_with("/main")
    );
}
