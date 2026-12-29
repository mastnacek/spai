//! `spai similar`: the same comparison as `add`, nothing is written.

#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::shared::capture::{Check, Match, Query, Thresholds, capture, compare};
use crate::shared::infra::db::Db;
use crate::shared::infra::openrouter::Llm;
use crate::shared::infra::projects::{Project, Scope};

pub struct Ctx<'a> {
    pub projects: &'a [Project],
    pub llm: Option<&'a dyn Llm>,
    /// Central database; `None` while there is none.
    pub db: Option<&'a Db>,
    pub limits: Thresholds,
    pub year: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// The project of the working folder (filled by the app).
    pub project: Option<Scope>,
    /// English title (the input's own when it could not be translated).
    pub title: String,
    pub title_cs: Option<String>,
    pub duplicates: Vec<Match>,
    pub related: Vec<Match>,
    pub check: Check,
    /// Messages for stderr.
    #[serde(skip)]
    pub warnings: Vec<String>,
}

pub fn run(ctx: &Ctx, text: &str) -> Result<Report, String> {
    let cap = capture(text, ctx.llm, ctx.year, false)?;
    let query = Query {
        title: cap.title_en.as_deref().unwrap_or(&cap.record.title),
        vector: cap.vector.as_deref().zip(cap.model.as_deref()),
    };
    let found = compare(ctx.db, ctx.projects, &query, ctx.limits)?;
    Ok(Report {
        project: None,
        title: cap.record.title,
        title_cs: cap.record.title_cs,
        duplicates: found.duplicates,
        related: found.related,
        check: found.check,
        warnings: cap.warnings,
    })
}
