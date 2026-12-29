//! Which backlogs exist: the project of the working directory, pi's cache, the
//! database and the own scan of the roots from `pi-projects.json`, merged.

pub mod config;
mod merge;
mod names;
mod resolve;
pub mod scan;
#[cfg(test)]
pub(crate) mod testgit;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_merge;
#[cfg(test)]
mod tests_names;
#[cfg(test)]
mod tests_resolve;
#[cfg(test)]
mod tests_scan;

use std::fs;
use std::path::{Path, PathBuf};

pub use names::find_by_name;
pub use resolve::{Resolved, map_worktree, resolve};
pub use merge::{Listed, SRC_CWD, SRC_DB, SRC_PI_CACHE, SRC_SCAN, Stored, merge};

/// Name and folder of the project a command works on (output header).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Scope {
    pub name: String,
    pub path: String,
}

impl Scope {
    pub fn new(name: String, root: &Path) -> Scope {
        Scope {
            name,
            path: path_key_slash(root),
        }
    }
}

fn path_key_slash(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    text.trim_end_matches('/').to_string()
}

/// A project with a SPAI backlog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub root: PathBuf,
    /// `docs/spai` or the older `.pi/spai`.
    pub spai_dir: PathBuf,
}

/// `docs/spai`, else `.pi/spai`, if the folder exists.
pub fn find_spai_dir(root: &Path) -> Option<PathBuf> {
    ["docs/spai", ".pi/spai"]
        .iter()
        .map(|rel| root.join(rel))
        .find(|dir| dir.is_dir())
}

/// True when the folder holds at least one `*.md` (not starting with a dot).
pub(crate) fn has_notes(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.ends_with(".md") && !name.starts_with('.')
        })
    })
}

/// Display name of a project folder.
pub fn name_of(root: &Path) -> String {
    root.file_name().map_or_else(
        || "project".to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Path for comparing: forward slashes, no trailing one; lower case on Windows.
pub fn path_key(path: &Path) -> String {
    let key = path.to_string_lossy().replace('\\', "/");
    let key = key.trim_end_matches('/');
    if cfg!(windows) {
        key.to_lowercase()
    } else {
        key.to_string()
    }
}

/// The project at exactly `root`, if it has a backlog folder (notes not required).
pub fn project_at(root: &Path) -> Option<Project> {
    let spai_dir = find_spai_dir(root)?;
    Some(Project {
        name: name_of(root),
        root: root.to_path_buf(),
        spai_dir,
    })
}

/// Projects with at least one note: the one of `cwd` first, then those in
/// `<home>/.pi/agent/pi-projects-cache.json`, each path once.
pub fn discover(cwd: &Path, home: Option<&Path>) -> Vec<Project> {
    merge(cwd, home, Stored::default())
        .into_iter()
        .map(|l| l.project)
        .collect()
}
