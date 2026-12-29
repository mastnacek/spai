//! `spai status`: how many records are in which status, and the plan steps.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::shared::entries::{Entry, load};
use crate::shared::infra::db::root_key;
use crate::shared::infra::projects::Project;
use crate::shared::kernel::index::Steps;

/// Known statuses in the order they are shown; others follow alphabetically.
const ORDER: [&str; 8] = [
    "todo",
    "working",
    "waiting",
    "done",
    "cancelled",
    "idea",
    "note",
    "inbox",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatusCount {
    pub status: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub name: String,
    pub path: String,
    pub total: usize,
    pub by_status: Vec<StatusCount>,
    /// Plan steps done and all, over the records that have a plan.
    pub steps: Option<Steps>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub all: bool,
    pub projects: Vec<Counts>,
    /// Over all the projects.
    pub total: Counts,
    #[serde(skip)]
    pub warnings: Vec<String>,
}

fn count(name: &str, path: &str, entries: &[&Entry]) -> Counts {
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut done, mut all) = (0, 0);
    for e in entries {
        *by.entry(e.status.as_str()).or_default() += 1;
        if let Some(s) = e.steps {
            done += s.done;
            all += s.total;
        }
    }
    let known = ORDER.iter().filter_map(|s| by.remove_entry(s));
    let known: Vec<(&str, usize)> = known.collect();
    let by_status = known
        .into_iter()
        .chain(by)
        .map(|(status, count)| StatusCount {
            status: status.to_string(),
            count,
        })
        .collect();
    Counts {
        name: name.to_string(),
        path: path.to_string(),
        total: entries.len(),
        by_status,
        steps: (all > 0).then_some(Steps { done, total: all }),
    }
}

pub fn run(projects: &[Project], all: bool) -> Report {
    let (entries, warnings) = load(projects);
    let rows = projects
        .iter()
        .map(|p| {
            let root = root_key(&p.root);
            let own: Vec<&Entry> = entries.iter().filter(|e| e.project_path == root).collect();
            count(&p.name, &root, &own)
        })
        .collect();
    let every: Vec<&Entry> = entries.iter().collect();
    Report {
        all,
        projects: rows,
        total: count("all", "", &every),
        warnings,
    }
}
