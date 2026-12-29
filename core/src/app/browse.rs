//! `list`, `show`, `set`, `status` and `search`: projects, database, client and
//! clock for the slices.

use super::clock::now_string;
use super::known::known;
use super::run::{Invocation, read_db, scope_of, select, write_db};
use crate::features::{
    delete as delete_slice, dep as dep_slice, list as list_slice, ready as ready_slice,
    search as search_slice, set as set_slice, where_cmd as where_slice,
};
use crate::features::{show as show_slice, status as status_slice};
use crate::shared::cmd_error::CmdError;
use crate::shared::infra::db::root_key;
use crate::shared::infra::openrouter::{Llm, OpenRouter};
use crate::shared::infra::projects::Project;
use crate::shared::infra::settings::{Env, load_api_key, load_settings};

/// Results of `search` when `--limit` is not given.
const DEFAULT_LIMIT: usize = 10;

/// The one project of the command (`--project` or the git root of the cwd).
fn one(inv: &Invocation, env: &Env) -> Result<Project, CmdError> {
    let mut selected = select(
        &Invocation {
            all: false,
            ..inv.clone()
        },
        env,
    )?;
    selected
        .pop()
        .ok_or_else(|| CmdError::Failed("no project".to_string()))
}

/// `spai list`.
pub fn list(inv: &Invocation, env: &Env) -> Result<list_slice::Report, CmdError> {
    let mut report = list_slice::run(
        &select(inv, env)?,
        inv.all,
        inv.status.as_deref(),
        inv.tag.as_deref(),
    )?;
    report.project = (!inv.all).then(|| scope_of(inv));
    Ok(report)
}

/// `spai ready`: the todo records nothing open blocks.
pub fn ready(inv: &Invocation, env: &Env) -> Result<ready_slice::Report, CmdError> {
    let mut report = ready_slice::run(&select(inv, env)?, inv.all)?;
    report.project = (!inv.all).then(|| scope_of(inv));
    Ok(report)
}

/// `spai dep <id> <blocker-id> [--remove]`; the id is `inv.text`.
pub fn dep(inv: &Invocation, env: &Env) -> Result<dep_slice::Report, CmdError> {
    dep_with(inv, env, &now_string())
}

pub fn dep_with(inv: &Invocation, env: &Env, now: &str) -> Result<dep_slice::Report, CmdError> {
    let project = one(inv, env)?;
    let ctx = dep_slice::Ctx {
        project: &project,
        now,
        remove: inv.remove,
    };
    dep_slice::run(&ctx, &inv.text, inv.blocker.as_deref().unwrap_or_default())
}

/// `spai show <id>`; the id is `inv.text`.
pub fn show(inv: &Invocation, env: &Env) -> Result<show_slice::Report, CmdError> {
    let db = read_db(env).ok().flatten();
    let mut report = show_slice::run(&one(inv, env)?, &inv.text, db.as_ref())?;
    report.english = inv.lang.as_deref() == Some("en");
    Ok(report)
}

/// `spai set <id> <status>`.
pub fn set(inv: &Invocation, env: &Env) -> Result<set_slice::Report, CmdError> {
    set_with(inv, env, &now_string())
}

pub fn set_with(inv: &Invocation, env: &Env, now: &str) -> Result<set_slice::Report, CmdError> {
    let project = one(inv, env)?;
    let status = inv.status.as_deref().unwrap_or_default();
    let (db, warning) = match write_db(env) {
        Ok(db) => (Some(db), None),
        Err(e) => (
            None,
            Some(format!("database unavailable ({e}): not updated")),
        ),
    };
    let ctx = set_slice::Ctx {
        project: &project,
        db: db.as_ref(),
        now,
        evidence: inv.evidence.as_deref(),
        source: inv.source.as_deref().unwrap_or("spai"),
    };
    let mut report = set_slice::run(&ctx, &inv.text, status)?;
    report.warnings.extend(warning);
    Ok(report)
}

/// `spai delete <id>`; the id is `inv.text`. `--dry-run` opens no database.
pub fn delete(inv: &Invocation, env: &Env) -> Result<delete_slice::Report, CmdError> {
    delete_with(inv, env, &now_string())
}

pub fn delete_with(
    inv: &Invocation,
    env: &Env,
    now: &str,
) -> Result<delete_slice::Report, CmdError> {
    let project = one(inv, env)?;
    let (db, warning) = if inv.dry_run {
        (None, None)
    } else {
        match write_db(env) {
            Ok(db) => (Some(db), None),
            Err(e) => (
                None,
                Some(format!("database unavailable ({e}): not updated")),
            ),
        }
    };
    let ctx = delete_slice::Ctx {
        project: &project,
        db: db.as_ref(),
        now,
        dry_run: inv.dry_run,
    };
    let mut report = delete_slice::run(&ctx, &inv.text)?;
    report.warnings.extend(warning);
    Ok(report)
}

/// `spai where`: the project of the cwd (or of `--project`) and why.
pub fn where_(inv: &Invocation) -> where_slice::Report {
    where_slice::run(&inv.cwd, inv.project.as_deref())
}

/// `spai status`.
pub fn status(inv: &Invocation, env: &Env) -> Result<status_slice::Report, CmdError> {
    let report = status_slice::run(&select(inv, env)?, inv.all);
    Ok(report)
}

/// `spai search`. Without a key only the words count.
pub fn search(inv: &Invocation, env: &Env) -> Result<search_slice::Report, CmdError> {
    let client = load_api_key(env).map(|key| OpenRouter::new(key, &load_settings(env)));
    search_with(inv, env, client.as_ref().map(|c| c as &dyn Llm))
}

pub fn search_with(
    inv: &Invocation,
    env: &Env,
    llm: Option<&dyn Llm>,
) -> Result<search_slice::Report, CmdError> {
    let projects = known(inv, env);
    let db = read_db(env)?;
    let ctx = search_slice::Ctx {
        projects: &projects,
        llm,
        db: db.as_ref(),
        only: inv.project.as_ref().map(|p| root_key(&inv.cwd.join(p))),
        limit: inv.limit.unwrap_or(DEFAULT_LIMIT),
    };
    search_slice::run(&ctx, &inv.text)
}
