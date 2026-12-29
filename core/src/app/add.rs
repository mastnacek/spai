//! `spai add` and `spai similar`: client, database, projects and clock for the slices.

use super::clock::now_string;
use super::known::known;
use super::run::{Invocation, read_db, scope_of, write_db};
use crate::features::add::{self as add_slice, AddError};
use crate::features::similar as similar_slice;
use crate::shared::capture::Thresholds;
use crate::shared::infra::openrouter::{Llm, OpenRouter};
use crate::shared::infra::settings::{Env, load_api_key, load_settings};

/// The OpenRouter client, if there is a key.
fn client(env: &Env) -> Option<OpenRouter> {
    Some(OpenRouter::new(load_api_key(env)?, &load_settings(env)))
}

fn limits(env: &Env) -> Thresholds {
    let s = load_settings(env);
    Thresholds::from_percent(s.similarity_threshold, s.related_threshold)
}

/// `spai add`. Without a key the record is written without translations and vector.
pub fn add(inv: &Invocation, env: &Env) -> Result<add_slice::Report, AddError> {
    let client = client(env);
    add_with(
        inv,
        env,
        client.as_ref().map(|c| c as &dyn Llm),
        &now_string(),
    )
}

/// `add` with a given client and time (tests use a fake client).
pub fn add_with(
    inv: &Invocation,
    env: &Env,
    llm: Option<&dyn Llm>,
    now: &str,
) -> Result<add_slice::Report, AddError> {
    let projects = known(inv, env);
    let (db, db_warning) = match write_db(env) {
        Ok(db) => (Some(db), None),
        Err(e) => (
            None,
            Some(format!(
                "database unavailable ({e}): similar records not checked"
            )),
        ),
    };
    let after: Vec<String> = inv
        .after
        .iter()
        .flat_map(|a| a.split(','))
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect();
    let ctx = add_slice::Ctx {
        cwd: &inv.cwd,
        projects: &projects,
        llm,
        db: db.as_ref(),
        limits: limits(env),
        now,
    };
    let input = add_slice::Input {
        text: &inv.text,
        project: inv.project.as_deref(),
        force: inv.force,
        source: inv.source.as_deref(),
        after: &after,
    };
    let mut report = add_slice::run(&ctx, &input)?;
    report.warnings.extend(db_warning);
    Ok(report)
}

/// `spai similar`: reads the database, writes nothing.
pub fn similar(inv: &Invocation, env: &Env) -> Result<similar_slice::Report, String> {
    let client = client(env);
    similar_with(
        inv,
        env,
        client.as_ref().map(|c| c as &dyn Llm),
        &now_string(),
    )
}

pub fn similar_with(
    inv: &Invocation,
    env: &Env,
    llm: Option<&dyn Llm>,
    now: &str,
) -> Result<similar_slice::Report, String> {
    let projects = known(inv, env);
    let db = read_db(env)?;
    let ctx = similar_slice::Ctx {
        projects: &projects,
        llm,
        db: db.as_ref(),
        limits: limits(env),
        year: now.get(..4).and_then(|y| y.parse().ok()).unwrap_or(1970),
    };
    let mut report = similar_slice::run(&ctx, &inv.text)?;
    report.project = Some(scope_of(inv));
    Ok(report)
}
