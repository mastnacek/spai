//! `spai ready`: the todo and waiting records of a backlog (every project with
//! `--all`) whose blockers are all done, cancelled or gone, newest first.

#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::shared::cmd_error::CmdError;
use crate::shared::entries::{Entry, load};
use crate::shared::infra::projects::{Project, Scope};
use crate::shared::kernel::model::Status;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Records of every project, so the output names the project.
    /// The project the command worked on (filled by the app; `None` with `--all`).
    pub project: Option<Scope>,
    pub all: bool,
    pub entries: Vec<Entry>,
    /// Messages for stderr (a blocker that no longer exists).
    #[serde(skip)]
    pub warnings: Vec<String>,
}

pub fn run(projects: &[Project], all: bool) -> Result<Report, CmdError> {
    let (mut entries, warnings) = load(projects);
    let workable = [Status::Todo.as_str(), Status::Waiting.as_str()];
    entries.retain(|e| {
        workable.contains(&e.status.as_str()) && e.open_blockers.as_ref().is_some_and(Vec::is_empty)
    });
    Ok(Report {
        all,
        project: None,
        entries,
        warnings,
    })
}
