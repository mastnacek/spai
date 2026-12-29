//! Which project a record goes to: `--project`, else the `@project` token,
//! else the default project of the working folder (nearest backlog, worktree
//! mapped to the main repo).

use std::path::Path;

use super::{AddError, Ctx, Input};
use crate::shared::infra::db::root_key;
use crate::shared::infra::projects::{Project, find_by_name, find_spai_dir, map_worktree, resolve as default_project};
use crate::shared::kernel::syntax::project_leaf;

pub(super) fn resolve(ctx: &Ctx, input: &Input, token: Option<&str>) -> Result<Project, AddError> {
    if let Some(path) = input.project {
        return at(ctx, path);
    }
    if let Some(token) = token {
        return by_token(ctx, token);
    }
    let found = default_project(ctx.cwd);
    if found.backlog.is_none() && !found.in_git {
        return Err(AddError::Usage(format!(
            "no project at {}: pass --project <folder> or use @project in the text",
            ctx.cwd.display()
        )));
    }
    Ok(named(ctx, &found.root))
}

fn at(ctx: &Ctx, root: &Path) -> Result<Project, AddError> {
    if !ctx.cwd.join(root).is_dir() {
        return Err(AddError::Usage(format!("not a folder: {}", root.display())));
    }
    Ok(named(ctx, &map_worktree(&ctx.cwd.join(root))))
}

/// `@name` (any case) from the project list, else `@path` of an existing folder.
fn by_token(ctx: &Ctx, token: &str) -> Result<Project, AddError> {
    if let Some(p) = find_by_name(ctx.projects, token).map_err(AddError::Usage)? {
        return Ok(p.clone());
    }
    if Path::new(token).is_dir() {
        return at(ctx, Path::new(token));
    }
    let names: Vec<&str> = ctx.projects.iter().map(|p| p.name.as_str()).collect();
    Err(AddError::Usage(format!(
        "unknown project @{token}; known: {}",
        names.join(", ")
    )))
}

/// The listed project at `root`, else one named after the folder.
fn named(ctx: &Ctx, root: &Path) -> Project {
    let key = root_key(root);
    if let Some(p) = ctx.projects.iter().find(|p| root_key(&p.root) == key) {
        return p.clone();
    }
    Project {
        name: project_leaf(&key).to_string(),
        root: root.to_path_buf(),
        spai_dir: find_spai_dir(root).unwrap_or_else(|| root.join("docs/spai")),
    }
}
