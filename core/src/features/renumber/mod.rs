//! `spai renumber <file>` and `spai renumber --duplicates`: a record whose id
//! another file carries gets the next free id (file name, heading, index row,
//! database rows). With `--duplicates` the oldest file of each group keeps its
//! id, the others are renumbered in file-name order. `--dry-run` only reports.

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_group;

use serde::Serialize;

use crate::shared::cmd_error::CmdError;
use crate::shared::infra::db::{Db, root_key, sync_record};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, Renumbered, StoreError};
use crate::shared::kernel::deps::number;
use crate::shared::kernel::naming::rename_id;

pub struct Ctx<'a> {
    pub project: &'a Project,
    /// Central database; `None` when it cannot be opened.
    pub db: Option<&'a Db>,
    /// Local time `YYYY-MM-DD HH:MM:SS`.
    pub now: &'a str,
    pub dry_run: bool,
    /// Renumber a record whose id is not duplicated.
    pub force: bool,
}

/// One record that got (or, with `--dry-run`, would get) a new id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Move {
    pub project: String,
    pub old_id: String,
    pub new_id: String,
    pub old_file: String,
    pub new_file: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Report {
    /// False for `--dry-run`: nothing was written.
    pub renumbered: bool,
    pub moves: Vec<Move>,
    #[serde(skip)]
    pub warnings: Vec<String>,
}

fn store_error(e: StoreError) -> CmdError {
    match e {
        StoreError::InvalidId(_) | StoreError::NotDuplicated(_) => CmdError::Usage(e.to_string()),
        other => CmdError::Failed(other.to_string()),
    }
}

fn heading_id(file: &str) -> String {
    crate::shared::kernel::naming::id_from_file_name(file).unwrap_or_default()
}

/// `SPAI-007`-style id of the next free number plus `skip`.
fn nth_id(next: &str, skip: u64) -> String {
    format!("SPAI-{:03}", number(next).unwrap_or(1) + skip)
}

fn applied(ctx: &Ctx, backlog: &Backlog, file: &str, report: &mut Report) -> Result<(), CmdError> {
    let root = root_key(&ctx.project.root);
    let mut db_warning = None;
    let done: Renumbered = backlog
        .renumber(file, ctx.force, ctx.now, |r| {
            if let Some(db) = ctx.db
                && let Err(e) = db
                    .rename_record(&root, &r.old.file_name, &r.new.file_name)
                    .and_then(|()| sync_record(db, &ctx.project.root, &r.new, ctx.now))
            {
                db_warning = Some(format!("record renumbered, database not updated: {e}"));
            }
        })
        .map_err(store_error)?;
    report.warnings.extend(done.warnings);
    report.warnings.extend(db_warning);
    report.moves.push(Move {
        project: ctx.project.name.clone(),
        old_id: heading_id(&done.old.file_name),
        new_id: done.new.record.id,
        old_file: done.old.file_name,
        new_file: done.new.file_name,
    });
    Ok(())
}

/// `spai renumber <file>`; `file` is a file name or path (an id only when unique).
pub fn run(ctx: &Ctx, file: &str) -> Result<Report, CmdError> {
    let backlog = Backlog::at(&ctx.project.spai_dir);
    let mut report = Report {
        renumbered: !ctx.dry_run,
        ..Report::default()
    };
    if ctx.dry_run {
        let old = backlog
            .renumber_check(file, ctx.force)
            .map_err(store_error)?;
        let new_id = backlog.next_id().map_err(store_error)?;
        report.moves.push(planned(ctx, &old.file_name, &new_id));
        return Ok(report);
    }
    applied(ctx, &backlog, file, &mut report)?;
    Ok(report)
}

fn planned(ctx: &Ctx, old_file: &str, new_id: &str) -> Move {
    Move {
        project: ctx.project.name.clone(),
        old_id: heading_id(old_file),
        new_id: new_id.to_string(),
        old_file: old_file.to_string(),
        new_file: rename_id(old_file, new_id).unwrap_or_else(|| old_file.to_string()),
    }
}

/// `spai renumber --duplicates` for one project: per group the oldest file
/// stays, the rest get new ids in file-name order.
pub fn run_duplicates(ctx: &Ctx) -> Result<Report, CmdError> {
    let backlog = Backlog::at(&ctx.project.spai_dir);
    let mut report = Report {
        renumbered: !ctx.dry_run,
        ..Report::default()
    };
    let groups = backlog.duplicate_groups().map_err(store_error)?;
    let mut order: Vec<String> = groups
        .iter()
        .flat_map(|g| g.iter().skip(1).map(|s| s.file_name.clone()))
        .collect();
    order.sort();
    let next = backlog.next_id().map_err(store_error)?;
    for (at, file) in (0u64..).zip(&order) {
        if ctx.dry_run {
            report.moves.push(planned(ctx, file, &nth_id(&next, at)));
        } else {
            applied(ctx, &backlog, file, &mut report)?;
        }
    }
    Ok(report)
}
