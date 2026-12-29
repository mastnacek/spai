//! Embeddings: one vector per record file and model.

use std::collections::HashMap;

use rusqlite::params;

use super::{Db, Result, sql};

/// A record with its vector, for similarity over all projects.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorRow {
    pub file: String,
    pub id: String,
    pub kind: String,
    pub title: String,
    pub title_en: Option<String>,
    pub tags: Vec<String>,
    pub vector: Vec<f32>,
}

fn encode(vector: &[f32]) -> Vec<u8> {
    vector.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub(super) fn decode(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

impl Db {
    /// Stores the vector of a file under a model; other models keep theirs.
    pub fn upsert_vector(
        &self,
        root: &str,
        file: &str,
        model: &str,
        vector: &[f32],
        text_hash: &str,
    ) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO embeddings
                     (project_root, file, model, dims, vector, text_hash)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    root,
                    file,
                    model,
                    vector.len() as i64,
                    encode(vector),
                    text_hash
                ],
            )
            .map_err(sql)?;
        Ok(())
    }

    /// The vector of a file under a model.
    pub fn vector(&self, root: &str, file: &str, model: &str) -> Result<Option<Vec<f32>>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT vector FROM embeddings
                 WHERE project_root = ?1 AND file = ?2 AND model = ?3",
            )
            .map_err(sql)?;
        let mut rows = stmt
            .query_map(params![root, file, model], |r| r.get::<_, Vec<u8>>(0))
            .map_err(sql)?;
        rows.next()
            .transpose()
            .map(|bytes| bytes.map(|b| decode(&b)))
            .map_err(sql)
    }

    /// Hash of the text each file's vector was made from, for one model.
    pub fn vector_hashes(&self, root: &str, model: &str) -> Result<HashMap<String, String>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT file, text_hash FROM embeddings
                 WHERE project_root = ?1 AND model = ?2",
            )
            .map_err(sql)?;
        let rows = stmt
            .query_map(params![root, model], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }

    /// Models that have at least one vector in the project.
    pub fn models_of(&self, root: &str) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT model FROM embeddings WHERE project_root = ?1 ORDER BY model")
            .map_err(sql)?;
        let rows = stmt.query_map([root], |r| r.get(0)).map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }

    /// Records of the project that have a vector under `model`, by file name.
    pub fn vectors_of(&self, root: &str, model: &str) -> Result<Vec<VectorRow>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT r.file, r.id, r.type, r.title, r.title_en, r.tags, e.vector
                 FROM embeddings e
                 JOIN records r ON r.project_root = e.project_root AND r.file = e.file
                 WHERE e.project_root = ?1 AND e.model = ?2
                 ORDER BY r.file",
            )
            .map_err(sql)?;
        let rows = stmt
            .query_map(params![root, model], |r| {
                let tags: String = r.get(5)?;
                let bytes: Vec<u8> = r.get(6)?;
                Ok(VectorRow {
                    file: r.get(0)?,
                    id: r.get(1)?,
                    kind: r.get(2)?,
                    title: r.get(3)?,
                    title_en: r.get(4)?,
                    tags: tags.split_whitespace().map(str::to_string).collect(),
                    vector: decode(&bytes),
                })
            })
            .map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }
}
