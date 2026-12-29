//! The Czech body of a record: a derived cache for display, keyed by record
//! and the hash of the English text it was made from.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};

use super::{Db, Result, sql};

/// A stored Czech body and the hash of the English text behind it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBody {
    pub body_hash: String,
    pub text: String,
}

impl Db {
    /// Stores (or replaces) the Czech body of a record.
    pub fn upsert_body_cs(&self, root: &str, file: &str, hash: &str, text: &str) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO body_cs (project_root, file, body_hash, text)
                 VALUES (?1, ?2, ?3, ?4)",
                params![root, file, hash, text],
            )
            .map(|_| ())
            .map_err(sql)
    }

    /// The Czech body of a record; `None` while there is none (or in a database
    /// that is older than the table).
    pub fn body_cs(&self, root: &str, file: &str) -> Result<Option<StoredBody>> {
        if self.version()? < 3 {
            return Ok(None);
        }
        self.conn
            .query_row(
                "SELECT body_hash, text FROM body_cs WHERE project_root = ?1 AND file = ?2",
                params![root, file],
                |r| {
                    Ok(StoredBody {
                        body_hash: r.get(0)?,
                        text: r.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(sql)
    }

    /// File name → hash of the English text behind the Czech body, for a project.
    pub fn body_hashes(&self, root: &str) -> Result<HashMap<String, String>> {
        if self.version()? < 3 {
            return Ok(HashMap::new());
        }
        let mut stmt = self
            .conn
            .prepare("SELECT file, body_hash FROM body_cs WHERE project_root = ?1")
            .map_err(sql)?;
        let rows = stmt
            .query_map([root], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }
}
