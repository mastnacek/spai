//! `spai check`: projects, the database to compare with, the model and the clock.

use super::clock::now_string;
use super::run::{Invocation, read_db, select};
use crate::features::check as check_slice;
use crate::shared::cmd_error::CmdError;
use crate::shared::infra::settings::{Env, load_settings};

/// `spai check [--project <path>|--all] [--fix]`. Only `--fix` writes, and only
/// into the backlog files and their `.index.json`; the database is read.
pub fn check(inv: &Invocation, env: &Env) -> Result<check_slice::Report, CmdError> {
    check_with(inv, env, &now_string())
}

pub fn check_with(inv: &Invocation, env: &Env, now: &str) -> Result<check_slice::Report, CmdError> {
    let selected = select(inv, env)?;
    let model = load_settings(env).embedding_model;
    let db = read_db(env)?;
    let ctx = check_slice::Ctx {
        db: db.as_ref(),
        model: &model,
        fix: inv.fix,
        now,
    };
    Ok(check_slice::run(&selected, &ctx))
}
