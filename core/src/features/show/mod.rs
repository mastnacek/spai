//! `spai show <id>`: one record, its fields and its body as they are in the file.

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cs;

use serde::Serialize;

use crate::shared::cmd_error::CmdError;
use crate::shared::entries::{Entry, entry_with_open};
use crate::shared::infra::czech_body;
use crate::shared::infra::db::{Db, root_key};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, StoreError};
use crate::shared::kernel::log::{self, LogEntry};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub entry: Entry,
    /// Text after the `# SPAI-NNN: …` header, unchanged (plan with its checkmarks).
    pub body: String,
    /// Entries of the `## Log` section, parsed.
    pub log: Vec<LogEntry>,
    /// `done_evidence` from the frontmatter.
    pub done_evidence: Option<String>,
    /// The body translated to Czech for display (a derived copy in the
    /// database); `null` while there is none.
    pub body_cs: Option<String>,
    /// The English text changed after `body_cs` was made; `spai reindex` renews it.
    pub body_cs_stale: bool,
    /// `--lang en`: the text output shows the original.
    #[serde(skip)]
    pub english: bool,
}

impl Report {
    /// The Czech body when it is up to date.
    pub fn fresh_body_cs(&self) -> Option<&str> {
        self.body_cs.as_deref().filter(|_| !self.body_cs_stale)
    }
}

/// `id` is `SPAI-007`, `spai-7` or `7`.
pub fn run(project: &Project, id: &str, db: Option<&Db>) -> Result<Report, CmdError> {
    let stored = Backlog::at(&project.spai_dir)
        .find(id)
        .map_err(|e| match e {
            StoreError::InvalidId(_) => CmdError::Usage(e.to_string()),
            other => CmdError::Failed(other.to_string()),
        })?;
    let czech = db
        .and_then(|db| czech_body::lookup(db, &root_key(&project.root), &stored).ok())
        .flatten();
    Ok(Report {
        entry: entry_with_open(project, &stored).map_err(CmdError::Failed)?,
        body_cs_stale: czech.as_ref().is_some_and(|c| c.stale),
        body_cs: czech.map(|c| c.text),
        english: false,
        log: log::parse(&stored.record.body),
        done_evidence: log::evidence(&stored.record.extra),
        body: stored.record.body,
    })
}
