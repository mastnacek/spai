use std::fs;

use super::*;
use crate::shared::infra::projects::testgit::{repo_with_worktree, same};
use crate::shared::infra::store::testdir::TestDir;

#[test]
fn nearest_backlog_in_a_monorepo() {
    let t = TestDir::new();
    fs::create_dir_all(t.path().join(".git")).expect("mkdir");
    fs::create_dir_all(t.path().join("plugin/docs/spai")).expect("mkdir");
    fs::create_dir_all(t.path().join("plugin/src")).expect("mkdir");
    let r = run(&t.path().join("plugin/src"), None);
    assert_eq!(r.project, "plugin");
    assert_eq!(r.reason, "nearest-backlog");
    assert!(r.backlog.is_some_and(|b| b.ends_with("plugin/docs/spai")));
    assert_eq!(r.worktree_from, None);
}

#[test]
fn git_root_without_backlog() {
    let t = TestDir::new();
    fs::create_dir_all(t.path().join(".git")).expect("mkdir");
    let r = run(t.path(), None);
    assert_eq!((r.reason, r.backlog), ("git-root", None));
}

#[test]
fn worktree_is_mapped_for_cwd_and_for_project() {
    let t = TestDir::new();
    let (main, wt) = (t.path().join("main"), t.path().join("main-task"));
    repo_with_worktree(&main, &wt);
    fs::create_dir_all(main.join("docs/spai")).expect("mkdir");
    let by_cwd = run(&wt, None);
    assert!(same(Path::new(&by_cwd.path), &main), "{}", by_cwd.path);
    assert!(by_cwd.worktree_from.is_some());
    assert_eq!(by_cwd.reason, "nearest-backlog");
    let explicit = run(t.path(), Some(&wt));
    assert!(same(Path::new(&explicit.path), &main), "{}", explicit.path);
    assert_eq!(explicit.reason, "explicit");
    assert!(explicit.worktree_from.is_some());
    assert!(explicit.backlog.is_some());
}
