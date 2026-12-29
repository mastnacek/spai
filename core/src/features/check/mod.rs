//! `spai check`: finds broken or inconsistent records and the stale
//! `.index.json` of a backlog; `--fix` repairs what is safe (the index, the
//! symbol and the SPAI line from the status). It never renumbers, renames or
//! deletes a file, never touches a status and never uses the network.

mod fix;
mod index;
mod lint;
mod record;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_fix;
#[cfg(test)]
mod tests_line;
#[cfg(test)]
mod tests_lint;

use serde::Serialize;

use crate::shared::infra::db::Db;
use crate::shared::infra::projects::Project;

/// Fixed by `spai check --fix`.
pub const FIX_SELF: &str = "spai check --fix";
/// Fixed by `spai reindex` (needs the network).
pub const FIX_REINDEX: &str = "spai reindex";
/// Fixed by `spai renumber --duplicates` (renames files, so `--fix` never does it).
pub const FIX_RENUMBER: &str = "spai renumber --duplicates";
/// Exit code while errors remain.
pub const EXIT_ERRORS: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub project: String,
    pub file: String,
    pub id: String,
    /// Czech.
    pub message: String,
    /// The command that fixes it.
    pub fix: Option<&'static str>,
}

impl Finding {
    pub(crate) fn new(code: &'static str, severity: Severity, message: impl Into<String>) -> Self {
        Finding {
            code,
            severity,
            project: String::new(),
            file: String::new(),
            id: String::new(),
            message: message.into(),
            fix: None,
        }
    }

    pub(crate) fn at(mut self, project: &str, file: &str, id: &str) -> Self {
        self.project = project.to_string();
        self.file = file.to_string();
        self.id = id.to_string();
        self
    }

    pub(crate) fn fixed_by(mut self, command: &'static str) -> Self {
        self.fix = Some(command);
        self
    }
}

/// What a `--fix` repaired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fixed {
    pub code: &'static str,
    pub project: String,
    pub file: String,
    pub id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// `--fix` was asked for.
    pub fix: bool,
    /// Names of the checked projects.
    pub projects: Vec<String>,
    /// What is left (after the fix, with `--fix`).
    pub findings: Vec<Finding>,
    pub fixed: Vec<Fixed>,
    pub errors: usize,
    pub warnings: usize,
}

impl Report {
    /// 0 clean or only warnings, 4 while errors remain.
    pub fn exit_code(&self) -> u8 {
        if self.errors > 0 { EXIT_ERRORS } else { 0 }
    }
}

/// What the check reads besides the files.
pub struct Ctx<'a> {
    /// The database to compare with; none while there is none (no database findings).
    pub db: Option<&'a Db>,
    pub model: &'a str,
    pub fix: bool,
    /// `YYYY-MM-DD HH:MM:SS` for the rebuilt index.
    pub now: &'a str,
}

pub fn run(projects: &[Project], ctx: &Ctx) -> Report {
    let mut findings = Vec::new();
    let mut fixed = Vec::new();
    for project in projects {
        let mut found = lint::project(project, ctx);
        if ctx.fix && found.iter().any(|f| f.fix == Some(FIX_SELF)) {
            let before = found.clone();
            fix::apply(project, &before, ctx.now);
            found = lint::project(project, ctx);
            for f in before.iter().filter(|f| f.fix == Some(FIX_SELF)) {
                if !found.iter().any(|g| same(f, g)) {
                    fixed.push(Fixed {
                        code: f.code,
                        project: f.project.clone(),
                        file: f.file.clone(),
                        id: f.id.clone(),
                        message: f.message.clone(),
                    });
                }
            }
        }
        findings.extend(found);
    }
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    Report {
        fix: ctx.fix,
        projects: projects.iter().map(|p| p.name.clone()).collect(),
        warnings: findings.len() - errors,
        errors,
        findings,
        fixed,
    }
}

fn same(a: &Finding, b: &Finding) -> bool {
    a.code == b.code && a.project == b.project && a.file == b.file && a.message == b.message
}
