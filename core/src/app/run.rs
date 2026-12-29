//! Gives each command its projects, settings, client and clock.

use std::path::PathBuf;

use super::clock::now_string;
use super::known::{known, listing};
use crate::features::{
    calibrate as calibrate_slice, projects as projects_slice, reindex as reindex_slice,
};
use crate::shared::cmd_error::CmdError;
use crate::shared::infra::db::{Db, db_path};
use crate::shared::infra::openrouter::{Llm, OpenRouter};
use crate::shared::infra::projects::{
    Project, Scope, find_by_name, map_worktree, name_of, project_at, resolve,
};
use crate::shared::infra::settings::{Env, load_api_key, load_settings};

/// The command line, parsed by the CLI.
#[derive(Debug, Clone, Default)]
pub struct Invocation {
    pub cwd: PathBuf,
    /// `--project <path>`.
    pub project: Option<PathBuf>,
    /// `--all`.
    pub all: bool,
    pub dry_run: bool,
    /// Text of `add` / `similar`.
    pub text: String,
    /// `--force`.
    pub force: bool,
    /// `--source <name>`.
    pub source: Option<String>,
    /// `--status` of `list`, the status argument of `set`.
    pub status: Option<String>,
    /// `--tag` of `list`.
    pub tag: Option<String>,
    /// `--limit` of `search`.
    pub limit: Option<usize>,
    /// Second argument of `dep`: the blocker.
    pub blocker: Option<String>,
    /// `--remove` of `dep`.
    pub remove: bool,
    /// `--after <id>[,<id>]` of `add`.
    pub after: Option<String>,
    /// `--rescan` of `projects`: scan the roots now.
    pub rescan: bool,
    /// `--fix` of `check`.
    pub fix: bool,
    /// `--evidence` of `set`.
    pub evidence: Option<String>,
    /// Second argument of `log`: the entry text.
    pub note: Option<String>,
    /// `--duplicates` of `renumber`.
    pub duplicates: bool,
    /// `--lang en|cs` of `show`: the language of the text output.
    pub lang: Option<String>,
    /// `--retranslate` of `reindex`.
    pub retranslate: bool,
}

/// The folder of the project: `--project` (a linked worktree maps to the main
/// worktree), else the default project of the cwd.
pub(super) fn root_of(inv: &Invocation) -> PathBuf {
    match &inv.project {
        Some(p) => map_worktree(&inv.cwd.join(p)),
        None => resolve(&inv.cwd).root,
    }
}

/// Name and folder of the project of the command, for the output header.
pub(super) fn scope_of(inv: &Invocation) -> Scope {
    let root = root_of(inv);
    Scope::new(name_of(&root), &root)
}

/// Projects a command works on: `--all`, `--project` (a folder, else the name of a
/// listed project), else the project of the cwd.
pub fn select(inv: &Invocation, env: &Env) -> Result<Vec<Project>, CmdError> {
    if inv.all {
        return Ok(known(inv, env));
    }
    let root = root_of(inv);
    if let Some(p) = project_at(&root) {
        return Ok(vec![p]);
    }
    let by_name = match inv.project.as_deref().and_then(|p| p.to_str()) {
        Some(name) => {
            let all = known(inv, env);
            find_by_name(&all, name).map_err(CmdError::Usage)?.cloned()
        }
        None => None,
    };
    by_name.map(|p| vec![p]).ok_or_else(|| {
        CmdError::Failed(format!(
            "projekt nemá backlog (docs/spai ani .pi/spai): {}",
            root.display()
        ))
    })
}

/// The database for reading: `None` when there is none yet; nothing is created.
pub(super) fn read_db(env: &Env) -> Result<Option<Db>, String> {
    match db_path(env) {
        Some(path) => Db::open_existing(&path),
        None => Ok(None),
    }
}

/// The database for writing; created on first use.
pub(super) fn write_db(env: &Env) -> Result<Db, String> {
    let path = db_path(env).ok_or("no place for the database (set SPAI_DB)")?;
    Db::open(&path)
}

/// `spai projects`: every project with a backlog; `--rescan` scans the roots first.
pub fn projects(inv: &Invocation, env: &Env) -> Result<projects_slice::Report, String> {
    let model = load_settings(env).embedding_model;
    let listed = listing(inv, env, inv.rescan);
    let mut report = projects_slice::run(&listed.projects, read_db(env)?.as_ref(), &model)?;
    report.scanned_at = listed.scan.and_then(|s| {
        chrono::DateTime::from_timestamp(s.at, 0).map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        })
    });
    report.scan_ms = listed.scan.map(|s| s.ms);
    Ok(report)
}

/// `spai reindex`. A real run needs the API key; a dry run never reads it.
pub fn reindex(inv: &Invocation, env: &Env) -> Result<reindex_slice::Report, CmdError> {
    let selected = select(inv, env)?;
    let settings = load_settings(env);
    let opts = reindex_slice::Options {
        dry_run: inv.dry_run,
        retranslate: inv.retranslate,
    };
    if inv.dry_run {
        let model = settings.embedding_model.as_str();
        return Ok(reindex_slice::run_with(
            &selected,
            read_db(env)?.as_ref(),
            None,
            model,
            opts,
            &now_string(),
        ));
    }
    let key = load_api_key(env).ok_or_else(|| {
        CmdError::Failed("no OpenRouter API key (OPENROUTER_API_KEY, api_key in spai-settings.json or ~/.pi/agent/auth.json)".to_string())
    })?;
    let db = write_db(env)?;
    let client = OpenRouter::new(key, &settings);
    let llm: &dyn Llm = &client;
    Ok(reindex_slice::run_with(
        &selected,
        Some(&db),
        Some(llm),
        llm.embedding_model(),
        opts,
        &now_string(),
    ))
}

/// `spai calibrate`: all projects, no network.
pub fn calibrate(inv: &Invocation, env: &Env) -> Result<calibrate_slice::Report, String> {
    let all = known(inv, env);
    let model = load_settings(env).embedding_model;
    calibrate_slice::run(&all, read_db(env)?.as_ref(), &model)
}
