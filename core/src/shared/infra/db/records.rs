//! Records and the full-text index.

use std::collections::{HashMap, HashSet};

use rusqlite::params;

use super::{Db, Result, sql};
use crate::shared::kernel::record::SpaiRecord;

/// What the database stores about a record besides the record itself.
pub struct RecordMeta<'a> {
    pub project_root: &'a str,
    pub file: &'a str,
    /// English title; `None` while a Czech title is not translated yet.
    pub title_en: Option<&'a str>,
    /// Hash of the vector text of the record as it is on disk.
    pub text_hash: &'a str,
    pub file_mtime: i64,
    pub updated_at: &'a str,
}

/// English title of a record and the hash it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredText {
    pub text_hash: String,
    pub title_en: Option<String>,
}

/// A full-text hit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub project_root: String,
    pub file: String,
}

/// Quoted words joined by a space (all must match); empty without a word.
fn match_query(query: &str) -> String {
    query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(" ")
}

impl Db {
    /// Inserts or replaces the row and the full-text entry of a record.
    pub fn upsert_record(&self, meta: &RecordMeta, r: &SpaiRecord) -> Result<()> {
        let tags = r.tags.join(" ");
        let tx = self.conn.unchecked_transaction().map_err(sql)?;
        tx.execute(
            "INSERT OR REPLACE INTO records (project_root, file, id, type, status, title,
                 title_en, title_cs, tags, text_hash, file_mtime, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                meta.project_root,
                meta.file,
                r.id,
                r.kind.as_str(),
                r.status.as_str(),
                r.title,
                meta.title_en,
                r.title_cs,
                tags,
                meta.text_hash,
                meta.file_mtime,
                meta.updated_at
            ],
        )
        .map_err(sql)?;
        tx.execute(
            "DELETE FROM records_fts WHERE project_root = ?1 AND file = ?2",
            params![meta.project_root, meta.file],
        )
        .map_err(sql)?;
        tx.execute(
            "INSERT INTO records_fts (project_root, file, title, title_en, title_cs, tags, body)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                meta.project_root,
                meta.file,
                r.title,
                meta.title_en.unwrap_or_default(),
                r.title_cs.as_deref().unwrap_or_default(),
                tags,
                r.body
            ],
        )
        .map_err(sql)?;
        tx.commit().map_err(sql)
    }

    /// English titles and hashes of the records of a project, by file name.
    pub fn record_texts(&self, root: &str) -> Result<HashMap<String, StoredText>> {
        let mut stmt = self
            .conn
            .prepare("SELECT file, text_hash, title_en FROM records WHERE project_root = ?1")
            .map_err(sql)?;
        let rows = stmt
            .query_map([root], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    StoredText {
                        text_hash: row.get(1)?,
                        title_en: row.get(2)?,
                    },
                ))
            })
            .map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }

    /// Number of record rows of a project.
    pub fn record_count(&self, root: &str) -> Result<usize> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM records WHERE project_root = ?1",
                [root],
                |r| r.get(0),
            )
            .map_err(sql)
    }

    /// Deletes rows (records, vectors, full-text) of files of the project
    /// that are not in `keep`; returns how many files went.
    pub fn prune(&self, root: &str, keep: &HashSet<String>) -> Result<usize> {
        let known: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT file FROM records WHERE project_root = ?1
                     UNION SELECT file FROM embeddings WHERE project_root = ?1
                     UNION SELECT file FROM body_cs WHERE project_root = ?1",
                )
                .map_err(sql)?;
            let rows = stmt.query_map([root], |r| r.get(0)).map_err(sql)?;
            rows.collect::<std::result::Result<_, _>>().map_err(sql)?
        };
        let gone: Vec<&String> = known.iter().filter(|f| !keep.contains(*f)).collect();
        let tx = self.conn.unchecked_transaction().map_err(sql)?;
        for file in &gone {
            for table in ["records", "embeddings", "records_fts", "body_cs"] {
                tx.execute(
                    &format!("DELETE FROM {table} WHERE project_root = ?1 AND file = ?2"),
                    params![root, file],
                )
                .map_err(sql)?;
            }
        }
        tx.commit().map_err(sql)?;
        Ok(gone.len())
    }

    /// Deletes one record: its row, vectors and full-text entry.
    pub fn delete_record(&self, root: &str, file: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction().map_err(sql)?;
        for table in ["records", "embeddings", "records_fts", "body_cs"] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE project_root = ?1 AND file = ?2"),
                params![root, file],
            )
            .map_err(sql)?;
        }
        tx.commit().map_err(sql)
    }

    /// Moves the rows (record, vectors, full text) of a file to a new file name.
    pub fn rename_record(&self, root: &str, from: &str, to: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction().map_err(sql)?;
        for table in ["records", "embeddings", "records_fts", "body_cs"] {
            tx.execute(
                &format!("UPDATE {table} SET file = ?3 WHERE project_root = ?1 AND file = ?2"),
                params![root, from, to],
            )
            .map_err(sql)?;
        }
        tx.commit().map_err(sql)
    }

    /// Records matching every word of `query` in title, English or Czech
    /// title, tags or body; accents are ignored. Best first.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Hit>> {
        let q = match_query(query);
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT project_root, file FROM records_fts WHERE records_fts MATCH ?1
                 ORDER BY rank LIMIT ?2",
            )
            .map_err(sql)?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = stmt
            .query_map(params![q, limit], |row| {
                Ok(Hit {
                    project_root: row.get(0)?,
                    file: row.get(1)?,
                })
            })
            .map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }
}
