//! `spai set <id> <status>`: changes the status of a record in the file (prefix
//! of its SPAI line, `status`, `spai_symbol`), in `.index.json` and in the database.
//! Other keys and the rest of the body stay as they are; the vector is kept.
//! `--evidence` (done only) also writes the log entry `done: <evidence>` and the
//! key `done_evidence`.

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_evidence;

use serde::Serialize;

use crate::shared::cmd_error::CmdError;
use crate::shared::entries::Entry;
use crate::shared::infra::db::{Db, sync_record};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, StoreError};
use crate::shared::kernel::log;
use crate::shared::kernel::model::Status;
use crate::shared::kernel::record::retarget_line;
use crate::shared::kernel::syntax::def_for_status;

pub struct Ctx<'a> {
    pub project: &'a Project,
    /// Central database; `None` when it cannot be opened.
    pub db: Option<&'a Db>,
    /// Local time `YYYY-MM-DD HH:MM:SS`.
    pub now: &'a str,
    /// `--evidence`: proof of done (a commit, a gate result); only with the status done.
    pub evidence: Option<&'a str>,
    /// Source of the log entry written with the evidence.
    pub source: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub entry: Entry,
    /// Status before the command.
    pub from: String,
    /// False when the record already had the status: nothing was written.
    pub changed: bool,
    #[serde(skip)]
    pub warnings: Vec<String>,
}

fn store_error(e: StoreError) -> CmdError {
    match e {
        StoreError::InvalidId(_) => CmdError::Usage(e.to_string()),
        other => CmdError::Failed(other.to_string()),
    }
}

pub fn run(ctx: &Ctx, id: &str, status: &str) -> Result<Report, CmdError> {
    let to = Status::from_arg(status).ok_or_else(|| {
        CmdError::Usage(format!(
            "unknown status \"{status}\": use todo, working, waiting, done, cancelled, idea, \
             note, inbox or a symbol (. / /. x z ? - #)"
        ))
    })?;
    let def =
        def_for_status(&to).ok_or_else(|| CmdError::Usage(format!("no prefix for {status}")))?;
    let evidence = match ctx.evidence.map(str::trim) {
        Some("") => return Err(CmdError::Usage("--evidence needs a text".to_string())),
        Some(_) if to != Status::Done => {
            return Err(CmdError::Usage(
                "--evidence is allowed only with the status done".to_string(),
            ));
        }
        other => other,
    };
    let backlog = Backlog::at(&ctx.project.spai_dir);
    let before = backlog.find(id).map_err(store_error)?;
    let from = before.record.status.as_str().to_string();
    if before.record.status == to && evidence.is_none() {
        return Ok(Report {
            entry: Entry::of(ctx.project, &before),
            from,
            changed: false,
            warnings: Vec::new(),
        });
    }
    let stored = backlog
        .update(&before.file_name, ctx.now, |r| {
            if r.status != to {
                if let Some(body) = retarget_line(&r.body, def.prefix) {
                    r.body = body;
                }
                r.status = to.clone();
                r.symbol = def.symbol.to_string();
            }
            if let Some(e) = evidence {
                r.body = log::append(&r.body, ctx.now, ctx.source, &format!("done: {e}"));
                log::set_evidence(&mut r.extra, e);
            }
            Ok(())
        })
        .map_err(store_error)?;
    let mut warnings = Vec::new();
    if let Some(db) = ctx.db
        && let Err(e) = sync_record(db, &ctx.project.root, &stored, ctx.now)
    {
        warnings.push(format!("record changed, database not updated: {e}"));
    }
    Ok(Report {
        entry: Entry::of(ctx.project, &stored),
        from,
        changed: true,
        warnings,
    })
}
