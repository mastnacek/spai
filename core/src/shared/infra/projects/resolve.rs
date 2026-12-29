//! The default project of a working folder (no `--project`, no `@project`):
//! the nearest folder with a backlog, not leaving the git repo; a linked git
//! worktree is mapped to the same folder of the main worktree first, so the
//! backlog of a worktree (deleted with it) is never chosen.

use std::fs;
use std::path::{Component, Path, PathBuf};

use super::find_spai_dir;

/// The project a working folder resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub root: PathBuf,
    /// Its backlog folder, if it has one.
    pub backlog: Option<PathBuf>,
    /// Root of the linked worktree the folder was mapped from.
    pub worktree_from: Option<PathBuf>,
    /// False when no git repo is above the folder (then the folder itself is the root).
    pub in_git: bool,
}

impl Resolved {
    /// Short code for `--json`: `nearest-backlog`, `git-root` or `cwd`.
    pub fn reason(&self) -> &'static str {
        match (&self.backlog, self.in_git) {
            (Some(_), _) => "nearest-backlog",
            (None, true) => "git-root",
            (None, false) => "cwd",
        }
    }
}

/// Lexical clean-up: `a/b/../c` becomes `a/c` (no disk access).
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn git_root(dir: &Path) -> Option<&Path> {
    // `.git` is a folder in a repo and a file in a worktree: `exists` covers both.
    dir.ancestors().find(|d| d.join(".git").exists())
}

/// Root of the main worktree when `root` is a linked worktree (its `.git` is a
/// file `gitdir: <main>/.git/worktrees/<name>` whose folder has `commondir`).
fn main_worktree(root: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(root.join(".git")).ok()?;
    let gitdir = root.join(text.lines().next()?.strip_prefix("gitdir:")?.trim());
    let common = fs::read_to_string(gitdir.join("commondir")).ok()?;
    let common = normalize(&gitdir.join(common.trim()));
    (common.file_name()? == ".git").then(|| common.parent().map(Path::to_path_buf))?
}

/// `path` inside a linked worktree becomes the same folder of the main worktree.
pub fn map_worktree(path: &Path) -> PathBuf {
    git_root(path)
        .and_then(|root| Some((main_worktree(root)?, path.strip_prefix(root).ok()?)))
        .map_or_else(|| path.to_path_buf(), |(main, rel)| main.join(rel))
}

/// The project of `cwd`: see the module description.
pub fn resolve(cwd: &Path) -> Resolved {
    let Some(root) = git_root(cwd) else {
        return Resolved {
            root: cwd.to_path_buf(),
            backlog: find_spai_dir(cwd),
            worktree_from: None,
            in_git: false,
        };
    };
    let main = main_worktree(root);
    let (start, stop) = match (&main, cwd.strip_prefix(root)) {
        (Some(main), Ok(rel)) => (main.join(rel), main.clone()),
        _ => (cwd.to_path_buf(), root.to_path_buf()),
    };
    let found = start
        .ancestors()
        .take_while(|d| d.starts_with(&stop))
        .find_map(|d| find_spai_dir(d).map(|b| (d.to_path_buf(), b)));
    let (project, backlog) = found.unzip();
    Resolved {
        root: project.unwrap_or(stop),
        backlog,
        worktree_from: main.map(|_| root.to_path_buf()),
        in_git: true,
    }
}
