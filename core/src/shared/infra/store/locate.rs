//! Finding the backlog folder of a project.

use std::path::Path;

use super::{BACKLOG_DIR, Backlog, Result, StoreError};
use crate::shared::infra::projects::{map_worktree, resolve};

pub(super) fn locate(cwd: &Path, project: Option<&Path>) -> Result<Backlog> {
    if let Some(project) = project {
        return Ok(Backlog::at(&map_worktree(project).join(BACKLOG_DIR)));
    }
    let found = resolve(cwd);
    if !found.in_git && found.backlog.is_none() {
        return Err(StoreError::NoBacklog(cwd.to_path_buf()));
    }
    let dir = found
        .backlog
        .unwrap_or_else(|| found.root.join(BACKLOG_DIR));
    Ok(Backlog::at(&dir))
}
