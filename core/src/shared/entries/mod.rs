//! A record as the reading commands (`list`, `show`, `set`, `status`) see
//! it: the fields of the file plus the project and path, newest first.

mod deps;
#[cfg(test)]
pub(crate) mod testkit;
#[cfg(test)]
pub(crate) mod testkit_deps;
#[cfg(test)]
mod tests;

use std::cmp::Reverse;

pub use deps::entry_with_open;

use serde::Serialize;

use crate::shared::infra::db::root_key;
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, Stored};
use crate::shared::kernel::index::Steps;
use crate::shared::kernel::naming::id_from_file_name;
use crate::shared::kernel::syntax::{parse_subtasks, progress};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub project: String,
    pub project_path: String,
    pub id: String,
    pub file: String,
    /// Absolute path of the file, with `/`.
    pub path: String,
    pub status: String,
    /// `spai_symbol`; empty for an inbox capture.
    pub symbol: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub title_cs: Option<String>,
    pub tags: Vec<String>,
    pub priority: Option<String>,
    pub deadline: Option<String>,
    pub timestamp: String,
    /// Plan checklist progress; absent without a plan.
    pub steps: Option<Steps>,
    /// Ids of the records that block this one (`blocked_by`).
    pub blocked_by: Vec<String>,
    /// The blockers that are not done or cancelled; absent where it was not worked out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_blockers: Option<Vec<String>>,
}

impl Entry {
    pub fn of(project: &Project, stored: &Stored) -> Entry {
        let r = &stored.record;
        let (done, total) = progress(&parse_subtasks(&r.body));
        Entry {
            project: project.name.clone(),
            project_path: root_key(&project.root),
            id: if r.id.is_empty() {
                id_from_file_name(&stored.file_name).unwrap_or_default()
            } else {
                r.id.clone()
            },
            file: stored.file_name.clone(),
            path: root_key(&stored.path),
            status: r.status.as_str().to_string(),
            symbol: r.symbol.clone(),
            kind: r.kind.as_str().to_string(),
            title: r.title.clone(),
            title_cs: r.title_cs.clone(),
            tags: r.tags.clone(),
            priority: r.facets.priority.clone(),
            deadline: r.facets.deadline.clone(),
            timestamp: r.timestamp.clone(),
            steps: (total > 0).then_some(Steps { done, total }),
            blocked_by: r.blocked_by.clone(),
            open_blockers: None,
        }
    }

    /// Czech title when there is one, else the title.
    pub fn shown(&self) -> &str {
        self.title_cs.as_deref().unwrap_or(&self.title)
    }
}

/// Every record of the projects, newest first. Files that cannot be read
/// come back as warnings.
pub fn load(projects: &[Project]) -> (Vec<Entry>, Vec<String>) {
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    for project in projects {
        match Backlog::at(&project.spai_dir).list() {
            Ok(listing) => {
                let first = entries.len();
                entries.extend(listing.records.iter().map(|s| Entry::of(project, s)));
                warnings.extend(deps::annotate(&listing, &mut entries[first..]));
                warnings.extend(
                    listing
                        .errors
                        .iter()
                        .map(|(p, why)| format!("{}: {why}", root_key(p))),
                );
            }
            Err(e) => warnings.push(format!("{}: {e}", project.name)),
        }
    }
    entries.sort_by_key(|e| Reverse((e.timestamp.clone(), e.file.clone())));
    (entries, warnings)
}
