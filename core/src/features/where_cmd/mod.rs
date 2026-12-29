//! `spai where`: the project the working folder resolves to, and why.

#[cfg(test)]
mod tests;

use std::path::Path;

use serde::Serialize;

use crate::shared::infra::projects::{find_spai_dir, map_worktree, name_of, resolve};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub project: String,
    pub path: String,
    /// The backlog folder; `None` when the project has none yet.
    pub backlog: Option<String>,
    /// `explicit` (--project), `nearest-backlog`, `git-root` (no backlog) or `cwd` (no git).
    pub reason: &'static str,
    /// Root of the linked git worktree the folder was mapped from.
    pub worktree_from: Option<String>,
}

fn slashes(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    text.trim_end_matches('/').to_string()
}

pub fn run(cwd: &Path, project: Option<&Path>) -> Report {
    if let Some(given) = project {
        let given = cwd.join(given);
        let root = map_worktree(&given);
        return Report {
            project: name_of(&root),
            path: slashes(&root),
            backlog: find_spai_dir(&root).map(|b| slashes(&b)),
            reason: "explicit",
            worktree_from: (root != given).then(|| slashes(&given)),
        };
    }
    let found = resolve(cwd);
    Report {
        project: name_of(&found.root),
        path: slashes(&found.root),
        reason: found.reason(),
        backlog: found.backlog.as_deref().map(slashes),
        worktree_from: found.worktree_from.as_deref().map(slashes),
    }
}
