//! `spai search`: meaning (cosine of vectors) and words (FTS5) together,
//! merged by Reciprocal Rank Fusion. Without a key or network only the words
//! count. A query in another language than English is not translated: the
//! vector model is multilingual and the full-text index holds the Czech title.

mod rank;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::shared::capture::Check;
use crate::shared::cmd_error::CmdError;
use crate::shared::infra::db::{Candidate, Db, root_key};
use crate::shared::infra::openrouter::Llm;
use crate::shared::infra::projects::{Project, find_spai_dir};
use crate::shared::infra::vectors::cosine;
use crate::shared::kernel::syntax::project_leaf;
use rank::{Ranked, fuse};

/// Candidates taken from each list before they are merged.
const POOL: usize = 50;

pub struct Ctx<'a> {
    pub projects: &'a [Project],
    pub llm: Option<&'a dyn Llm>,
    /// Central database; `None` while there is none.
    pub db: Option<&'a Db>,
    /// Only this project (its `root_key`); else all.
    pub only: Option<String>,
    pub limit: usize,
}

/// Which list found the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Vector,
    Text,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    pub project: String,
    pub id: String,
    pub status: String,
    pub title: String,
    pub title_cs: Option<String>,
    /// Reciprocal Rank Fusion score.
    pub score: f64,
    /// Cosine with the query, when the vector list had the record.
    pub similarity: Option<f64>,
    pub source: Source,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub query: String,
    /// `vector` when the query was embedded, else `text`.
    pub check: Check,
    pub results: Vec<Hit>,
    #[serde(skip)]
    pub warnings: Vec<String>,
}

type Key = (String, String);

fn key(c: &Candidate) -> Key {
    (c.project_root.clone(), c.file.clone())
}

fn hit(c: &Candidate, ranked: &Ranked, projects: &[Project]) -> Hit {
    let project = projects
        .iter()
        .find(|p| root_key(&p.root) == c.project_root)
        .map_or_else(
            || project_leaf(&c.project_root).to_string(),
            |p| p.name.clone(),
        );
    let root = Path::new(&c.project_root);
    let dir = find_spai_dir(root).unwrap_or_else(|| root.join("docs/spai"));
    let round = |x: f32| (f64::from(x) * 10_000.0).round() / 10_000.0;
    Hit {
        project,
        id: c.id.clone(),
        status: c.status.clone(),
        title: c.title.clone(),
        title_cs: c.title_cs.clone(),
        score: round(ranked.score),
        similarity: ranked.similarity.map(round),
        source: ranked.source,
        path: root_key(&dir.join(&c.file)),
    }
}

pub fn run(ctx: &Ctx, query: &str) -> Result<Report, CmdError> {
    if query.trim().is_empty() {
        return Err(CmdError::Usage(
            "nothing to search for: the query is empty".into(),
        ));
    }
    let mut report = Report {
        query: query.to_string(),
        check: Check::Text,
        results: Vec::new(),
        warnings: Vec::new(),
    };
    let Some(db) = ctx.db else {
        report
            .warnings
            .push("no database yet: run `spai reindex --all` first".to_string());
        return Ok(report);
    };
    let wanted = |root: &str| ctx.only.as_deref().is_none_or(|o| o == root);
    let details: HashMap<Key, Candidate> = db
        .title_candidates()?
        .into_iter()
        .filter(|c| wanted(&c.project_root))
        .map(|c| (key(&c), c))
        .collect();
    let text: Vec<Key> = db
        .search(query, details.len().max(POOL))?
        .into_iter()
        .map(|h| (h.project_root, h.file))
        .filter(|k| details.contains_key(k))
        .take(POOL)
        .collect();
    let mut vector: Vec<(Key, f32)> = Vec::new();
    match ctx.llm {
        None => report
            .warnings
            .push("no OpenRouter API key: searching by words only, not by meaning".to_string()),
        Some(llm) => match llm.embed(&[query]) {
            Ok(mut v) if v.len() == 1 => {
                let q = v.remove(0);
                for c in db.vector_candidates(llm.embedding_model())? {
                    if wanted(&c.project_root) {
                        vector.push((key(&c), cosine(&q, &c.vector)));
                    }
                }
                vector.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                vector.truncate(POOL);
                report.check = Check::Vector;
            }
            Ok(_) => report
                .warnings
                .push("OpenRouter returned a wrong number of vectors: words only".to_string()),
            Err(e) => report
                .warnings
                .push(format!("embedding failed ({e}): searching by words only")),
        },
    }
    for (k, ranked) in fuse(&text, &vector).into_iter().take(ctx.limit) {
        if let Some(c) = details.get(&k) {
            report.results.push(hit(c, &ranked, ctx.projects));
        }
    }
    Ok(report)
}
