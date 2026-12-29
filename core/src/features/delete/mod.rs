//! `spai delete <id>`: removes the record file, its row in `.index.json` and its
//! rows in the database (record, vectors, full text). The id is never used
//! again: the index keeps `lastId`. `--dry-run` only reports.

#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::shared::cmd_error::CmdError;
use crate::shared::entries::Entry;
use crate::shared::infra::db::{Db, root_key};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, StoreError};

pub struct Ctx<'a> {
    pub project: &'a Project,
    /// Central database; `None` when it cannot be opened.
    pub db: Option<&'a Db>,
    /// Local time `YYYY-MM-DD HH:MM:SS`.
    pub now: &'a str,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub id: String,
    pub project: String,
    /// Absolute path of the file, with `/`.
    pub path: String,
    pub title: String,
    pub title_cs: Option<String>,
    /// False for `--dry-run`: nothing was removed.
    pub deleted: bool,
    #[serde(skip)]
    pub warnings: Vec<String>,
}

impl Report {
    /// Czech title when there is one, else the title.
    pub fn shown(&self) -> &str {
        self.title_cs.as_deref().unwrap_or(&self.title)
    }
}

fn store_error(e: StoreError) -> CmdError {
    match e {
        StoreError::InvalidId(_) => CmdError::Usage(e.to_string()),
        other => CmdError::Failed(other.to_string()),
    }
}

fn report(entry: Entry, deleted: bool, warnings: Vec<String>) -> Report {
    Report {
        id: entry.id,
        project: entry.project,
        path: entry.path,
        title: entry.title,
        title_cs: entry.title_cs,
        deleted,
        warnings,
    }
}

/// `id` is `SPAI-007`, `spai-7` or `7`.
pub fn run(ctx: &Ctx, id: &str) -> Result<Report, CmdError> {
    let backlog = Backlog::at(&ctx.project.spai_dir);
    if ctx.dry_run {
        let stored = backlog.find(id).map_err(store_error)?;
        return Ok(report(Entry::of(ctx.project, &stored), false, Vec::new()));
    }
    let root = root_key(&ctx.project.root);
    let mut warnings = Vec::new();
    let stored = backlog
        .delete(id, ctx.now, |s| {
            if let Some(db) = ctx.db
                && let Err(e) = db.delete_record(&root, &s.file_name)
            {
                warnings.push(format!("record deleted, database not updated: {e}"));
            }
        })
        .map_err(store_error)?;
    Ok(report(Entry::of(ctx.project, &stored), true, warnings))
}
