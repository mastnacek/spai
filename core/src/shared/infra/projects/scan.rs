//! Own project scan: walks the configured roots and finds the folders that
//! hold a backlog (`docs/spai` or `.pi/spai` with `*.md` or `.index.json`).

use std::fs;
use std::path::{Path, PathBuf};

use super::config::ScanConfig;
use super::path_key;

/// Folders never searched (besides hidden ones).
const SKIPPED: [&str; 3] = ["node_modules", "target", "dist"];

/// A project the scan found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub root: PathBuf,
    pub name: String,
    /// The scan root it was found under.
    pub under: PathBuf,
}

/// True when the folder holds a `*.md` (not starting with a dot) or `.index.json`.
fn has_backlog_files(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (name.ends_with(".md") && !name.starts_with('.')) || name == ".index.json"
        })
    })
}

fn is_project(dir: &Path) -> bool {
    ["docs/spai", ".pi/spai"]
        .iter()
        .any(|rel| has_backlog_files(&dir.join(rel)))
}

fn excluded(cfg: &ScanConfig, dir: &Path) -> bool {
    let key = path_key(dir);
    cfg.excluded.iter().map(|e| path_key(e)).any(|e| {
        !e.is_empty() && (key == e || key.strip_prefix(&e).is_some_and(|r| r.starts_with('/')))
    })
}

fn walk(cfg: &ScanConfig, dir: &Path, depth: usize, under: &Path, out: &mut Vec<Found>) {
    if excluded(cfg, dir) {
        return;
    }
    if is_project(dir) {
        let name = dir.file_name().map_or_else(
            || "project".to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        out.push(Found {
            root: dir.to_path_buf(),
            name,
            under: under.to_path_buf(),
        });
    }
    if depth >= cfg.max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let in_docs = dir.file_name().is_some_and(|n| n == "docs");
    let mut children: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .filter(|(name, _)| {
            !name.starts_with('.')
                && !SKIPPED.contains(&name.as_str())
                && !(in_docs && name == "spai")
        })
        .collect();
    children.sort();
    for (_, path) in children {
        walk(cfg, &path, depth + 1, under, out);
    }
}

/// Every project under the roots of `cfg`, each root once, in path order.
pub fn scan(cfg: &ScanConfig) -> Vec<Found> {
    let mut out = Vec::new();
    for root in &cfg.roots {
        if root.is_dir() {
            walk(cfg, root, 0, root, &mut out);
        }
    }
    out
}
