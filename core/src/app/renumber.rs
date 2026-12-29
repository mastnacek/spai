//! `spai renumber`: projects, database and clock for the slice.

use super::clock::now_string;
use super::run::{Invocation, select, write_db};
use crate::features::renumber as renumber_slice;
use crate::shared::cmd_error::CmdError;
use crate::shared::infra::settings::Env;

/// `spai renumber <file>` (the file is `inv.text`) or `spai renumber --duplicates
/// [--project <path> | --all]`. `--dry-run` opens no database.
pub fn renumber(inv: &Invocation, env: &Env) -> Result<renumber_slice::Report, CmdError> {
    renumber_with(inv, env, &now_string())
}

pub fn renumber_with(
    inv: &Invocation,
    env: &Env,
    now: &str,
) -> Result<renumber_slice::Report, CmdError> {
    if inv.all && !inv.duplicates {
        return Err(CmdError::Usage(
            "--all goes only with --duplicates".to_string(),
        ));
    }
    let projects = select(inv, env)?;
    let mut report = renumber_slice::Report {
        renumbered: !inv.dry_run,
        ..renumber_slice::Report::default()
    };
    let db = if inv.dry_run {
        None
    } else {
        match write_db(env) {
            Ok(db) => Some(db),
            Err(e) => {
                report
                    .warnings
                    .push(format!("database unavailable ({e}): not updated"));
                None
            }
        }
    };
    for project in &projects {
        let ctx = renumber_slice::Ctx {
            project,
            db: db.as_ref(),
            now,
            dry_run: inv.dry_run,
            force: inv.force,
        };
        let part = if inv.duplicates {
            renumber_slice::run_duplicates(&ctx)?
        } else {
            renumber_slice::run(&ctx, &inv.text)?
        };
        report.moves.extend(part.moves);
        report.warnings.extend(part.warnings);
    }
    Ok(report)
}
