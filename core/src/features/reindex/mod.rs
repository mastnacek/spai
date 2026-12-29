//! `spai reindex`: rebuilds `.index.json` and fills in missing or outdated
//! rows, English texts and vectors in the central database. Record files
//! (`*.md`) change only where `pending` or a missing `title_cs` asks for it
//! (see `files`); `--dry-run` counts the work and changes nothing, not even
//! the database.

mod body;
mod files;
mod project;
mod retranslate;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_czech;
#[cfg(test)]
mod tests_db;
#[cfg(test)]
mod tests_files;

use serde::Serialize;

use crate::shared::infra::db::Db;
use crate::shared::infra::openrouter::Llm;
use crate::shared::infra::projects::Project;

/// What happened (or, with `--dry-run`, would happen) in one project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProjectReport {
    pub name: String,
    pub path: String,
    pub records: usize,
    /// Files in the backlog that could not be read.
    pub unreadable: usize,
    /// Entries of the rebuilt `.index.json`; `None` on a dry run.
    pub index_entries: Option<usize>,
    /// Records with a vector once the run is done (dry run: now).
    pub vectors: usize,
    /// Titles that need an English translation.
    pub to_translate: usize,
    pub to_embed: usize,
    /// Embeddings requests the `to_embed` texts need.
    pub embed_calls: usize,
    /// Record files with `pending` work or a missing `title_cs`.
    pub to_fix: usize,
    pub translated: usize,
    pub embedded: usize,
    /// Czech titles added to record files.
    pub titles_cs: usize,
    /// Record files translated into English (`translate_en`).
    pub files_translated: usize,
    /// Record files whose English title followed an edited Czech one (`retitle_en`).
    pub files_retitled: usize,
    /// Czech titles that `--retranslate` would make again.
    pub to_retranslate: usize,
    /// Czech titles made again and changed.
    pub retranslated: usize,
    /// Bodies whose Czech display copy is missing, stale or (`--retranslate`) to be made again.
    pub bodies_to_translate: usize,
    /// Translations those bodies need.
    pub body_calls: usize,
    /// Czech display copies made.
    pub bodies_cs: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub records: usize,
    pub vectors: usize,
    pub to_translate: usize,
    pub to_embed: usize,
    pub embed_calls: usize,
    pub to_fix: usize,
    pub translated: usize,
    pub embedded: usize,
    pub titles_cs: usize,
    pub files_translated: usize,
    pub files_retitled: usize,
    pub to_retranslate: usize,
    pub retranslated: usize,
    pub bodies_to_translate: usize,
    pub body_calls: usize,
    pub bodies_cs: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub dry_run: bool,
    pub model: String,
    pub projects: Vec<ProjectReport>,
    pub totals: Totals,
}

impl Report {
    /// True when any project reported an error.
    pub fn has_errors(&self) -> bool {
        self.totals.errors > 0
    }
}

/// What a run does besides the usual.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// Count only; call and write nothing.
    pub dry_run: bool,
    /// Make the Czech titles and bodies again with the current prompt.
    pub retranslate: bool,
}

/// Reindexes `projects`. `db` and `llm` are needed unless `dry_run` (a dry
/// run only reads `db` when it exists); `model` is the embedding model the
/// vectors must come from.
pub fn run(
    projects: &[Project],
    db: Option<&Db>,
    llm: Option<&dyn Llm>,
    model: &str,
    dry_run: bool,
    now: &str,
) -> Report {
    let opts = Options {
        dry_run,
        retranslate: false,
    };
    run_with(projects, db, llm, model, opts, now)
}

/// [`run`] with options.
pub fn run_with(
    projects: &[Project],
    db: Option<&Db>,
    llm: Option<&dyn Llm>,
    model: &str,
    opts: Options,
    now: &str,
) -> Report {
    let reports: Vec<ProjectReport> = projects
        .iter()
        .map(|p| project::process(p, db, llm, model, opts, now))
        .collect();
    let mut totals = Totals::default();
    for r in &reports {
        totals.records += r.records;
        totals.vectors += r.vectors;
        totals.to_translate += r.to_translate;
        totals.to_embed += r.to_embed;
        totals.embed_calls += r.embed_calls;
        totals.to_fix += r.to_fix;
        totals.titles_cs += r.titles_cs;
        totals.files_translated += r.files_translated;
        totals.files_retitled += r.files_retitled;
        totals.to_retranslate += r.to_retranslate;
        totals.retranslated += r.retranslated;
        totals.bodies_to_translate += r.bodies_to_translate;
        totals.body_calls += r.body_calls;
        totals.bodies_cs += r.bodies_cs;
        totals.translated += r.translated;
        totals.embedded += r.embedded;
        totals.errors += r.errors.len();
    }
    Report {
        dry_run: opts.dry_run,
        model: model.to_string(),
        projects: reports,
        totals,
    }
}
