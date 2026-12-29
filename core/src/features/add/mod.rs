//! `spai add`: writes a record unless a similar one exists in any project.
//!
//! Order: project (cheap, before any call), translations and vector, the
//! comparison with every project, then the write. A duplicate stops the
//! write (exit code 3) unless `--force`. The write itself never needs the
//! network: what is missing stays in `pending`.

mod after;
mod persist;
mod target;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_czech;
#[cfg(test)]
mod tests_fix;

use std::fmt;
use std::path::Path;

use serde::Serialize;

use crate::shared::capture::{
    Check, Comparison, Match, Query, Thresholds, capture, compare, peek_project,
};
use crate::shared::infra::db::{Db, root_key};
use crate::shared::infra::openrouter::Llm;
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::Backlog;
use crate::shared::kernel::record::with_spai_line;

/// What the command works with.
pub struct Ctx<'a> {
    pub cwd: &'a Path,
    /// Projects with a backlog (names for `@project`).
    pub projects: &'a [Project],
    pub llm: Option<&'a dyn Llm>,
    /// Central database; `None` when it cannot be opened.
    pub db: Option<&'a Db>,
    pub limits: Thresholds,
    /// Local time `YYYY-MM-DD HH:MM:SS`.
    pub now: &'a str,
}

/// The command line.
pub struct Input<'a> {
    pub text: &'a str,
    pub project: Option<&'a Path>,
    pub force: bool,
    pub source: Option<&'a str>,
    /// `--after`: ids of the records the new one is blocked by.
    pub after: &'a [String],
}

/// Wrong use (exit code 2) or a failure (exit code 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddError {
    Usage(String),
    Failed(String),
}

impl AddError {
    pub fn code(&self) -> u8 {
        match self {
            AddError::Usage(_) => 2,
            AddError::Failed(_) => 1,
        }
    }
}

impl fmt::Display for AddError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (AddError::Usage(m) | AddError::Failed(m)) = self;
        f.write_str(m)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// False when duplicates stopped the write.
    pub written: bool,
    pub id: Option<String>,
    pub project: String,
    /// Folder of the project the record went to (or would have gone to).
    pub project_path: String,
    pub path: Option<String>,
    pub title: String,
    pub title_cs: Option<String>,
    pub pending: Vec<String>,
    pub duplicates: Vec<Match>,
    pub related: Vec<Match>,
    pub check: Check,
    /// Messages for stderr.
    #[serde(skip)]
    pub warnings: Vec<String>,
}

impl Report {
    /// 0 written, 3 a similar record exists.
    pub fn exit_code(&self) -> u8 {
        if self.written { 0 } else { 3 }
    }
}

fn year_of(now: &str) -> i32 {
    now.get(..4).and_then(|y| y.parse().ok()).unwrap_or(1970)
}

pub fn run(ctx: &Ctx, input: &Input) -> Result<Report, AddError> {
    let year = year_of(ctx.now);
    let project = target::resolve(ctx, input, peek_project(input.text, year).as_deref())?;
    let blockers = after::resolve(&Backlog::at(&project.spai_dir), input.after)?;
    let mut cap = capture(input.text, ctx.llm, year, true).map_err(AddError::Usage)?;
    let query = Query {
        title: cap.title_en.as_deref().unwrap_or(&cap.record.title),
        vector: cap.vector.as_deref().zip(cap.model.as_deref()),
    };
    let mut report = Report {
        written: false,
        id: None,
        project: project.name.clone(),
        project_path: root_key(&project.root),
        path: None,
        title: cap.record.title.clone(),
        title_cs: cap.record.title_cs.clone(),
        pending: cap.record.pending.clone(),
        duplicates: Vec::new(),
        related: Vec::new(),
        check: Check::Text,
        warnings: std::mem::take(&mut cap.warnings),
    };
    // Cheap early answer: a duplicate stops the command before the disk is touched.
    let early = compare(ctx.db, ctx.projects, &query, ctx.limits).map_err(AddError::Failed)?;
    report.check = early.check;
    report.duplicates = early.duplicates;
    report.related = early.related;
    if !report.duplicates.is_empty() && !input.force {
        return Ok(report);
    }
    cap.record.blocked_by = blockers;
    cap.record.source = Some(input.source.unwrap_or("spai").to_string());
    cap.record.facets.project = Some(project.name.clone());
    cap.record.facets.project_path = Some(root_key(&project.root));
    cap.record.body = with_spai_line(&cap.record, &cap.record.body);
    let backlog = Backlog::at(&project.spai_dir);
    let today = ctx.now.get(..10).unwrap_or(ctx.now);
    // Under the lock: compare again (another `add` may have written since the
    // early answer), write, and enter the record in the database before the
    // next writer can compare.
    let mut under_lock: Option<Result<Comparison, String>> = None;
    let mut persisted: Option<Result<(), String>> = None;
    let created = backlog
        .create_guarded(
            cap.record.clone(),
            today,
            ctx.now,
            || {
                let again = compare(ctx.db, ctx.projects, &query, ctx.limits);
                let go = match &again {
                    Ok(c) => c.duplicates.is_empty() || input.force,
                    Err(_) => false,
                };
                under_lock = Some(again);
                go
            },
            |created| {
                if let Some(db) = ctx.db {
                    persisted = Some(persist::persist(
                        db,
                        &backlog,
                        &created.id,
                        &cap,
                        &project,
                        ctx.now,
                    ));
                }
            },
        )
        .map_err(|e| AddError::Failed(e.to_string()))?;
    if let Some(found) = under_lock {
        let found = found.map_err(AddError::Failed)?;
        report.check = found.check;
        report.duplicates = found.duplicates;
        report.related = found.related;
    }
    let Some(created) = created else {
        return Ok(report);
    };
    report.written = true;
    report.id = Some(created.id.clone());
    report.path = Some(root_key(&created.path));
    match persisted {
        Some(Err(e)) => report
            .warnings
            .push(format!("record written, database not updated: {e}")),
        Some(Ok(())) => {
            if let (Some(db), Some(llm)) = (ctx.db, ctx.llm) {
                match persist::czech_body((db, llm), &backlog, &created.id, &project) {
                    Ok(english) => report.warnings.extend(english.into_iter().map(|l| {
                        format!("Czech body: part left in English (kept term changed): {l}")
                    })),
                    Err(e) => report
                        .warnings
                        .push(format!("record written, Czech body not translated: {e}")),
                }
            }
        }
        None => {}
    }
    Ok(report)
}
