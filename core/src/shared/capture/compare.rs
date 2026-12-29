//! Compares a new record with the records of every project: by cosine of the
//! vectors, or, without a vector, by the same normalized title.

use std::cmp::Ordering;
use std::path::Path;

use serde::Serialize;

use crate::shared::infra::db::{Candidate, Db, root_key};
use crate::shared::infra::projects::{Project, find_spai_dir};
use crate::shared::infra::vectors::cosine;
use crate::shared::kernel::syntax::project_leaf;

/// Most candidates listed per band.
const MAX_PER_BAND: usize = 5;

/// Cosine limits as fractions (`0.85`, `0.80`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    pub duplicate: f32,
    pub related: f32,
}

impl Thresholds {
    pub fn from_percent(duplicate: u8, related: u8) -> Thresholds {
        Thresholds {
            duplicate: f32::from(duplicate) / 100.0,
            related: f32::from(related) / 100.0,
        }
    }
}

/// What is compared: the English title and, when there is one, the vector with its model.
pub struct Query<'a> {
    pub title: &'a str,
    pub vector: Option<(&'a [f32], &'a str)>,
}

/// How the comparison was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Check {
    Vector,
    Text,
}

/// A record that is similar to the new one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Match {
    pub project: String,
    pub id: String,
    /// Czech title when the record has one, else its title.
    pub title: String,
    pub score: f32,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub check: Check,
    pub duplicates: Vec<Match>,
    pub related: Vec<Match>,
}

fn normalize(title: &str) -> String {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn describe(c: &Candidate, score: f32, projects: &[Project]) -> Match {
    let project = projects
        .iter()
        .find(|p| root_key(&p.root) == c.project_root)
        .map_or_else(
            || project_leaf(&c.project_root).to_string(),
            |p| p.name.clone(),
        );
    let root = Path::new(&c.project_root);
    let dir = find_spai_dir(root).unwrap_or_else(|| root.join("docs/spai"));
    Match {
        project,
        id: c.id.clone(),
        title: c.title_cs.clone().unwrap_or_else(|| c.title.clone()),
        score: (score * 1000.0).round() / 1000.0,
        path: root_key(&dir.join(&c.file)),
    }
}

/// Scores of the candidates against the query, best first.
fn scored(db: Option<&Db>, query: &Query) -> Result<(Check, Vec<(Candidate, f32)>), String> {
    let mut out: Vec<(Candidate, f32)> = Vec::new();
    let check = if let Some((vector, model)) = query.vector {
        if let Some(db) = db {
            for c in db.vector_candidates(model)? {
                let score = cosine(vector, &c.vector);
                out.push((c, score));
            }
        }
        Check::Vector
    } else {
        let wanted = normalize(query.title);
        if let Some(db) = db.filter(|_| !wanted.is_empty()) {
            for c in db.title_candidates()? {
                let title = c.title_en.as_deref().unwrap_or(&c.title);
                if normalize(title) == wanted {
                    out.push((c, 1.0));
                }
            }
        }
        Check::Text
    };
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
    Ok((check, out))
}

/// Duplicates (score at or above `duplicate`) and related records (from
/// `related` up), at most five of each, best first. `db` is `None` while
/// there is no database: nothing is similar then.
pub fn compare(
    db: Option<&Db>,
    projects: &[Project],
    query: &Query,
    limits: Thresholds,
) -> Result<Comparison, String> {
    let (check, list) = scored(db, query)?;
    let mut duplicates = Vec::new();
    let mut related = Vec::new();
    for (c, score) in &list {
        let band = if *score >= limits.duplicate {
            &mut duplicates
        } else if *score >= limits.related {
            &mut related
        } else {
            continue;
        };
        if band.len() < MAX_PER_BAND {
            band.push(describe(c, *score, projects));
        }
    }
    Ok(Comparison {
        check,
        duplicates,
        related,
    })
}
