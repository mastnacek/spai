//! `spai calibrate`: cosine of every pair of vectors over all projects, as a
//! histogram (step 0.05) and a few example pairs per band from 0.50 up — the
//! basis for choosing `similarity_threshold`. Needs no network.

#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::shared::infra::db::{Db, root_key};
use crate::shared::infra::projects::Project;
use crate::shared::infra::vectors::{cosine, vector_text};

/// Most examples shown per band.
pub const EXAMPLES_PER_BAND: usize = 5;
/// Histogram step.
const STEP: f32 = 0.05;
/// First band that gets examples.
const BANDS_FROM: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Side {
    pub project: String,
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Example {
    pub score: f32,
    pub a: Side,
    pub b: Side,
}

/// Histogram bucket `[from, from + 0.05)`; the last one includes 1.0.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bucket {
    pub from: f32,
    pub count: usize,
}

/// Band `[from, to)`; `to` is `None` for "0.85 and more".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Band {
    pub from: f32,
    pub to: Option<f32>,
    pub count: usize,
    pub examples: Vec<Example>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub model: String,
    pub vectors: usize,
    pub pairs: usize,
    /// Projects whose vectors come from another model and were left out.
    pub skipped_projects: Vec<String>,
    pub histogram: Vec<Bucket>,
    pub bands: Vec<Band>,
}

struct Entry {
    side: Side,
    vector: Vec<f32>,
}

fn load_entries(
    projects: &[Project],
    db: &Db,
    model: &str,
    skipped: &mut Vec<String>,
) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for p in projects {
        let root = root_key(&p.root);
        let models = db.models_of(&root)?;
        if !models.is_empty() && !models.iter().any(|m| m == model) {
            skipped.push(p.name.clone());
            continue;
        }
        for row in db.vectors_of(&root, model)? {
            let title = row.title_en.as_deref().unwrap_or(&row.title);
            let id = if row.id.is_empty() {
                row.file.clone()
            } else {
                row.id.clone()
            };
            entries.push(Entry {
                side: Side {
                    project: p.name.clone(),
                    id,
                    text: vector_text(&row.kind, title, &row.tags),
                },
                vector: row.vector,
            });
        }
    }
    Ok(entries)
}

fn bucket_of(score: f32) -> usize {
    let last = (2.0 / STEP) as usize - 1;
    (((score + 1.0) / STEP + 1e-4).floor().max(0.0) as usize).min(last)
}

/// `n` entries spread evenly over `items` (all of them if there are fewer).
fn spread<T: Clone>(items: &[T], n: usize) -> Vec<T> {
    if items.len() <= n {
        return items.to_vec();
    }
    (0..n).map(|k| items[k * items.len() / n].clone()).collect()
}

/// Cosine of all pairs of vectors made with `model`; without a database
/// there are none.
pub fn run(projects: &[Project], db: Option<&Db>, model: &str) -> Result<Report, String> {
    let mut skipped = Vec::new();
    let entries = match db {
        Some(db) => load_entries(projects, db, model, &mut skipped)?,
        None => Vec::new(),
    };
    let buckets = (2.0 / STEP) as usize;
    let mut counts = vec![0_usize; buckets];
    let mut high: Vec<(f32, usize, usize)> = Vec::new();
    let mut pairs = 0;
    for (i, a) in entries.iter().enumerate() {
        for (j, b) in entries.iter().enumerate().skip(i + 1) {
            let score = cosine(&a.vector, &b.vector);
            pairs += 1;
            let bucket = bucket_of(score);
            counts[bucket] += 1;
            if bucket >= buckets / 2 + BANDS_FROM {
                high.push((score, i, j));
            }
        }
    }
    high.sort_by(|x, y| x.0.total_cmp(&y.0));
    let from = |bucket: usize| bucket as f32 * STEP - 1.0;
    let histogram = counts
        .iter()
        .enumerate()
        .filter(|(_, c)| **c > 0)
        .map(|(b, c)| Bucket {
            from: round2(from(b)),
            count: *c,
        })
        .collect();
    let first = buckets / 2 + BANDS_FROM;
    let last = buckets - 3;
    let bands = (first..=last)
        .map(|b| {
            let in_band: Vec<&(f32, usize, usize)> = high
                .iter()
                .filter(|(s, _, _)| bucket_of(*s) == b || (b == last && bucket_of(*s) > last))
                .collect();
            let examples = spread(&in_band, EXAMPLES_PER_BAND)
                .into_iter()
                .map(|(score, i, j)| Example {
                    score: *score,
                    a: entries[*i].side.clone(),
                    b: entries[*j].side.clone(),
                })
                .collect();
            Band {
                from: round2(from(b)),
                to: (b != last).then(|| round2(from(b + 1))),
                count: in_band.len(),
                examples,
            }
        })
        .collect();
    Ok(Report {
        model: model.to_string(),
        vectors: entries.len(),
        pairs,
        skipped_projects: skipped,
        histogram,
        bands,
    })
}

fn round2(x: f32) -> f32 {
    (x * 100.0).round() / 100.0
}
