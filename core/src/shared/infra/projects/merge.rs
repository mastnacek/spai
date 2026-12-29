//! The project list: the sources merged by normalized path.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::names::make_unique;
use super::{Project, has_notes, path_key, project_at, resolve};

pub const SRC_CWD: &str = "cwd";
pub const SRC_PI_CACHE: &str = "pi-cache";
pub const SRC_DB: &str = "db";
pub const SRC_SCAN: &str = "scan";

/// A project and the sources that know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub project: Project,
    pub sources: Vec<String>,
}

/// What the sources hold, besides the working folder and pi's cache.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stored<'a> {
    /// Roots of the records in the database.
    pub db_roots: &'a [String],
    /// Roots of the last own scan.
    pub scanned: &'a [PathBuf],
}

#[derive(Deserialize)]
struct Cache {
    #[serde(default)]
    projects: Vec<CachedProject>,
}

#[derive(Deserialize)]
struct CachedProject {
    name: String,
    path: String,
}

/// Projects of the four sources, each path once: the one of `cwd` first, then
/// pi's cache (`<home>/.pi/agent/pi-projects-cache.json`), the database, the
/// scan. The name is the cache's when it knows the project, else the folder's.
/// Cwd, cache and database count only with at least one note; the scan decided
/// for its own.
pub fn merge(cwd: &Path, home: Option<&Path>, stored: Stored) -> Vec<Listed> {
    let mut list: Vec<Listed> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut add = |source: &str, name: Option<String>, root: PathBuf| {
        let Some(mut project) = project_at(&root) else {
            return;
        };
        if source != SRC_SCAN && !has_notes(&project.spai_dir) {
            return;
        }
        if let Some(name) = name {
            project.name = name;
        }
        if let Some(&at) = index.get(&path_key(&root)) {
            let known = &mut list[at];
            if source == SRC_PI_CACHE {
                known.project.name = project.name;
            }
            known.sources.push(source.to_string());
            return;
        }
        index.insert(path_key(&root), list.len());
        list.push(Listed {
            project,
            sources: vec![source.to_string()],
        });
    };
    add(SRC_CWD, None, resolve(cwd).root);
    let cache = home
        .map(|h| h.join(".pi/agent/pi-projects-cache.json"))
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Cache>(&t).ok());
    for p in cache.map(|c| c.projects).unwrap_or_default() {
        add(SRC_PI_CACHE, Some(p.name), PathBuf::from(p.path));
    }
    for root in stored.db_roots {
        add(SRC_DB, None, PathBuf::from(root));
    }
    for root in stored.scanned {
        add(SRC_SCAN, None, root.clone());
    }
    make_unique(&mut list);
    list
}
