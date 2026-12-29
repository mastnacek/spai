//! `spai log <id> "<text>"`: appends an entry `- YYYY-MM-DD HH:MM (<source>) <text>`
//! to the `## Log` section of the record body (created once, at the end), under
//! the backlog lock. The text is stored as given: no translation, no vector change;
//! the full text in the database is refreshed.

#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::shared::cmd_error::CmdError;
use crate::shared::entries::Entry;
use crate::shared::infra::db::{Db, sync_record};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, StoreError};
use crate::shared::kernel::log::{self, LogEntry};

pub struct Ctx<'a> {
    pub project: &'a Project,
    /// Central database; `None` when it cannot be opened.
    pub db: Option<&'a Db>,
    /// Local time `YYYY-MM-DD HH:MM:SS`.
    pub now: &'a str,
    /// Who writes the entry (`--source`).
    pub source: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub entry: Entry,
    /// The entry that was appended.
    pub logged: LogEntry,
    #[serde(skip)]
    pub warnings: Vec<String>,
}

pub fn run(ctx: &Ctx, id: &str, text: &str) -> Result<Report, CmdError> {
    if text.trim().is_empty() {
        return Err(CmdError::Usage("log needs a text".to_string()));
    }
    let stored = Backlog::at(&ctx.project.spai_dir)
        .update(id, ctx.now, |r| {
            r.body = log::append(&r.body, ctx.now, ctx.source, text);
            Ok(())
        })
        .map_err(|e| match e {
            StoreError::InvalidId(_) => CmdError::Usage(e.to_string()),
            other => CmdError::Failed(other.to_string()),
        })?;
    let mut warnings = Vec::new();
    if let Some(db) = ctx.db
        && let Err(e) = sync_record(db, &ctx.project.root, &stored, ctx.now)
    {
        warnings.push(format!("record changed, database not updated: {e}"));
    }
    let logged = log::parse(&stored.record.body)
        .pop()
        .ok_or_else(|| CmdError::Failed("log entry not found after writing".to_string()))?;
    Ok(Report {
        entry: Entry::of(ctx.project, &stored),
        logged,
        warnings,
    })
}
