//! Rows for the similarity check: records of every project.

use rusqlite::params;

use super::vectors::decode;
use super::{Db, Result, sql};

/// A record of some project, as the similarity check sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub project_root: String,
    pub file: String,
    pub id: String,
    pub title: String,
    pub title_en: Option<String>,
    pub title_cs: Option<String>,
    pub status: String,
    /// Empty for [`Db::title_candidates`].
    pub vector: Vec<f32>,
}

const COLUMNS: &str = "r.project_root, r.file, r.id, r.title, r.title_en, r.title_cs, r.status";

fn row(r: &rusqlite::Row, vector: Vec<f32>) -> rusqlite::Result<Candidate> {
    Ok(Candidate {
        project_root: r.get(0)?,
        file: r.get(1)?,
        id: r.get(2)?,
        title: r.get(3)?,
        title_en: r.get(4)?,
        title_cs: r.get(5)?,
        status: r.get(6)?,
        vector,
    })
}

impl Db {
    /// Every record of every project that has a vector under `model`.
    pub fn vector_candidates(&self, model: &str) -> Result<Vec<Candidate>> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {COLUMNS}, e.vector FROM embeddings e
                 JOIN records r ON r.project_root = e.project_root AND r.file = e.file
                 WHERE e.model = ?1"
            ))
            .map_err(sql)?;
        let rows = stmt
            .query_map(params![model], |r| {
                let bytes: Vec<u8> = r.get(7)?;
                row(r, decode(&bytes))
            })
            .map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }

    /// Every record of every project, without vectors.
    pub fn title_candidates(&self) -> Result<Vec<Candidate>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM records r"))
            .map_err(sql)?;
        let rows = stmt.query_map([], |r| row(r, Vec::new())).map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }
}
