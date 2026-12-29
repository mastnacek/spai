use std::fs;
use std::path::Path;

use super::testgit::{repo_with_worktree, same};
use super::*;
use crate::shared::infra::store::testdir::TestDir;

fn dirs(root: &Path, rels: &[&str]) {
    for rel in rels {
        fs::create_dir_all(root.join(rel)).expect("mkdir");
    }
}

#[test]
fn monorepo_plugin_with_its_own_backlog_wins_over_the_root() {
    let t = TestDir::new();
    let root = t.path();
    dirs(
        root,
        &[
            ".git",
            "docs/spai",
            "plugins/p/docs/spai",
            "plugins/p/src",
            "other",
        ],
    );
    for (cwd, want) in [
        ("plugins/p", "plugins/p"),
        ("plugins/p/src", "plugins/p"),
        ("", ""),
        ("other", ""),
    ] {
        let r = resolve(&root.join(cwd));
        assert!(same(&r.root, &root.join(want)), "{cwd}: {:?}", r.root);
        assert_eq!(r.reason(), "nearest-backlog");
        assert_eq!(r.worktree_from, None);
    }
}

#[test]
fn legacy_pi_spai_counts_as_a_backlog() {
    let t = TestDir::new();
    dirs(t.path(), &[".git", "a/.pi/spai", "a/b"]);
    let r = resolve(&t.path().join("a/b"));
    assert!(same(&r.root, &t.path().join("a")));
}

#[test]
fn search_stops_at_the_git_root_and_falls_back_to_it() {
    let t = TestDir::new();
    dirs(t.path(), &["docs/spai", "repo/.git", "repo/sub"]);
    let r = resolve(&t.path().join("repo/sub"));
    assert!(same(&r.root, &t.path().join("repo")), "{:?}", r.root);
    assert_eq!(r.backlog, None);
    assert_eq!(r.reason(), "git-root");
}

#[test]
fn without_git_the_folder_itself_is_the_project() {
    let t = TestDir::new();
    let r = resolve(t.path());
    if !t.path().ancestors().any(|d| d.join(".git").exists()) {
        assert_eq!(r.root, t.path());
        assert_eq!(r.reason(), "cwd");
    }
}

#[test]
fn worktree_maps_to_the_same_folder_of_the_main_repo() {
    let t = TestDir::new();
    let (main, wt) = (t.path().join("main"), t.path().join("main-task"));
    repo_with_worktree(&main, &wt);
    dirs(
        &main,
        &["docs/spai", "plugins/p/docs/spai", "plugins/p/src"],
    );
    // A backlog inside the worktree is never chosen.
    dirs(
        &wt,
        &["docs/spai", "plugins/p/src", "plugins/p/docs/spai", "new"],
    );
    for (cwd, want) in [
        ("", ""),
        ("plugins/p", "plugins/p"),
        ("plugins/p/src", "plugins/p"),
        ("new", ""),
    ] {
        let r = resolve(&wt.join(cwd));
        assert!(same(&r.root, &main.join(want)), "{cwd}: {:?}", r.root);
        assert!(same(r.worktree_from.as_deref().expect("from"), &wt));
        assert!(r.backlog.is_some_and(|b| b.starts_with(&r.root)));
    }
    assert!(same(&map_worktree(&wt), &main));
    assert!(same(
        &map_worktree(&wt.join("plugins/p")),
        &main.join("plugins/p")
    ));
    assert_eq!(map_worktree(&main), main, "the main worktree is not mapped");
}

#[test]
fn worktree_of_a_repo_without_backlog_resolves_to_the_main_root() {
    let t = TestDir::new();
    let (main, wt) = (t.path().join("main"), t.path().join("main-task"));
    repo_with_worktree(&main, &wt);
    dirs(&wt, &["docs/spai"]);
    let r = resolve(&wt);
    assert!(same(&r.root, &main), "{:?}", r.root);
    assert_eq!(r.backlog, None);
    assert_eq!(r.reason(), "git-root");
}
