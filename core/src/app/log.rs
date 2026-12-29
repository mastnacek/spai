//! `spai log`: project, database and clock for the slice.

use super::clock::now_string;
use super::run::{Invocation, select, write_db};
use crate::features::log as log_slice;
use crate::shared::cmd_error::CmdError;
use crate::shared::infra::settings::Env;

/// `spai log <id> "<text>"`; the id is `inv.text`, the entry `inv.note`.
pub fn log(inv: &Invocation, env: &Env) -> Result<log_slice::Report, CmdError> {
    log_with(inv, env, &now_string())
}

pub fn log_with(inv: &Invocation, env: &Env, now: &str) -> Result<log_slice::Report, CmdError> {
    let project = select(
        &Invocation {
            all: false,
            ..inv.clone()
        },
        env,
    )?
    .pop()
    .ok_or_else(|| CmdError::Failed("no project".to_string()))?;
    let (db, warning) = match write_db(env) {
        Ok(db) => (Some(db), None),
        Err(e) => (
            None,
            Some(format!("database unavailable ({e}): not updated")),
        ),
    };
    let ctx = log_slice::Ctx {
        project: &project,
        db: db.as_ref(),
        now,
        source: inv.source.as_deref().unwrap_or("spai"),
    };
    let mut report = log_slice::run(&ctx, &inv.text, inv.note.as_deref().unwrap_or_default())?;
    report.warnings.extend(warning);
    Ok(report)
}
