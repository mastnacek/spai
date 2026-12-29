//! Throw-away git repos and linked worktrees for tests (inside a `TestDir`).

use std::path::Path;
use std::process::Command;

/// Runs `git` in `dir` with a fixed identity; panics when it fails.
pub(crate) fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-C"])
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A repo with one (empty) commit at `main`, plus a linked worktree at `wt`.
pub(crate) fn repo_with_worktree(main: &Path, wt: &Path) {
    std::fs::create_dir_all(main).expect("mkdir");
    git(main, &["init", "-q"]);
    git(main, &["commit", "-q", "--allow-empty", "-m", "x"]);
    git(
        main,
        &["worktree", "add", "-q", "-b", "wt", &wt.to_string_lossy()],
    );
}

/// Same folder, whatever the spelling (short names, slashes, `..`).
pub(crate) fn same(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}
