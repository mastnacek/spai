//! Projects found by the own scan, and when the scan ran.

use rusqlite::params;

use super::{Db, Result, sql};

/// A project of the last scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedRow {
    pub path: String,
    pub name: String,
    /// The scan root it was found under.
    pub source: String,
}

/// When the last scan ran (epoch seconds) and how long it took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanState {
    pub at: i64,
    pub ms: u64,
}

impl Db {
    fn has_table(&self, name: &str) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [name],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .map_err(sql)
    }

    /// Replaces the stored scan: the projects (`last_seen` = `at`) and the scan time.
    pub fn replace_scan(&self, rows: &[ScannedRow], at: i64, ms: u64) -> Result<()> {
        let tx = self.conn.unchecked_transaction().map_err(sql)?;
        tx.execute("DELETE FROM scanned_projects", [])
            .map_err(sql)?;
        for r in rows {
            tx.execute(
                "INSERT OR REPLACE INTO scanned_projects (path, name, source, last_seen)
                 VALUES (?1, ?2, ?3, ?4)",
                params![r.path, r.name, r.source, at],
            )
            .map_err(sql)?;
        }
        for (key, value) in [("scan_at", at.to_string()), ("scan_ms", ms.to_string())] {
            tx.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
                params![key, value],
            )
            .map_err(sql)?;
        }
        tx.commit().map_err(sql)
    }

    /// The projects of the last scan, by path; none before the first scan.
    pub fn scanned_projects(&self) -> Result<Vec<ScannedRow>> {
        if !self.has_table("scanned_projects")? {
            return Ok(Vec::new());
        }
        let mut stmt = self
            .conn
            .prepare("SELECT path, name, source FROM scanned_projects ORDER BY path")
            .map_err(sql)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ScannedRow {
                    path: r.get(0)?,
                    name: r.get(1)?,
                    source: r.get(2)?,
                })
            })
            .map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }

    /// When the last scan ran; `None` before the first one.
    pub fn scan_state(&self) -> Result<Option<ScanState>> {
        if !self.has_table("meta")? {
            return Ok(None);
        }
        let get = |key: &str| -> Result<Option<i64>> {
            let value: Option<String> = self
                .conn
                .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
                .map(Some)
                .or_else(|e| match e {
                    rusqlite::Error::QueryReturnedNoRows => Ok(None),
                    other => Err(other),
                })
                .map_err(sql)?;
            Ok(value.and_then(|v| v.parse().ok()))
        };
        let (Some(at), ms) = (get("scan_at")?, get("scan_ms")?) else {
            return Ok(None);
        };
        Ok(Some(ScanState {
            at,
            ms: ms.and_then(|m| u64::try_from(m).ok()).unwrap_or(0),
        }))
    }

    /// Roots of the projects that have records, by path.
    pub fn record_roots(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT project_root FROM records ORDER BY project_root")
            .map_err(sql)?;
        let rows = stmt.query_map([], |r| r.get(0)).map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }
}
