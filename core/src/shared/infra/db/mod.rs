//! Central SQLite database `index.db`: records of all projects, their English
//! titles, embeddings and a full-text index. It is a derived cache; the `*.md`
//! files stay the source of truth and `spai reindex --all` rebuilds it.
//!
//! `user_version` holds the schema version; a newer database is refused.

mod body_cs;
mod candidates;
mod records;
mod scanned;
mod sync;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_body;
#[cfg(test)]
mod tests_scan;
mod vectors;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

pub use body_cs::StoredBody;
pub use candidates::Candidate;
pub use records::{Hit, RecordMeta, StoredText};
pub use scanned::{ScanState, ScannedRow};
pub use sync::sync_record;
pub use vectors::VectorRow;

use crate::shared::infra::settings::Env;

pub type Result<T> = std::result::Result<T, String>;

const SCHEMA_VERSION: i64 = 3;
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

const SCHEMA_V1: &str = "
CREATE TABLE records (
    project_root TEXT NOT NULL,
    file         TEXT NOT NULL,
    id           TEXT NOT NULL,
    type         TEXT NOT NULL,
    status       TEXT NOT NULL,
    title        TEXT NOT NULL,
    title_en     TEXT,
    title_cs     TEXT,
    tags         TEXT NOT NULL,
    text_hash    TEXT NOT NULL,
    file_mtime   INTEGER NOT NULL,
    updated_at   TEXT NOT NULL,
    PRIMARY KEY (project_root, file)
) WITHOUT ROWID;
CREATE TABLE embeddings (
    project_root TEXT NOT NULL,
    file         TEXT NOT NULL,
    model        TEXT NOT NULL,
    dims         INTEGER NOT NULL,
    vector       BLOB NOT NULL,
    text_hash    TEXT NOT NULL,
    PRIMARY KEY (project_root, file, model)
) WITHOUT ROWID;
CREATE VIRTUAL TABLE records_fts USING fts5(
    project_root UNINDEXED, file UNINDEXED,
    title, title_en, title_cs, tags, body,
    tokenize = 'unicode61 remove_diacritics 2'
);
";

/// Version 2: the own project scan (see `scanned`).
const SCHEMA_V2: &str = "
CREATE TABLE scanned_projects (
    path      TEXT NOT NULL PRIMARY KEY,
    name      TEXT NOT NULL,
    source    TEXT NOT NULL,
    last_seen INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE meta (
    key   TEXT NOT NULL PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;
";

/// Version 3: the Czech body for display (see `body_cs`).
const SCHEMA_V3: &str = "
CREATE TABLE body_cs (
    project_root TEXT NOT NULL,
    file         TEXT NOT NULL,
    body_hash    TEXT NOT NULL,
    text         TEXT NOT NULL,
    PRIMARY KEY (project_root, file)
) WITHOUT ROWID;
";

/// Open connection to the database.
pub struct Db {
    conn: Connection,
}

impl std::fmt::Debug for Db {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Db")
    }
}

/// Error text for a SQLite failure.
pub(super) fn sql(e: rusqlite::Error) -> String {
    format!("database: {e}")
}

/// Key of a project in the database: its root with forward slashes, no trailing one.
pub fn root_key(root: &Path) -> String {
    let text = root.to_string_lossy().replace('\\', "/");
    text.trim_end_matches('/').to_string()
}

/// `SPAI_DB`, else `<LOCALAPPDATA>/spai/index.db`, else `~/.local/share/spai/index.db`.
pub fn db_path(env: &Env) -> Option<PathBuf> {
    if let Some(path) = &env.db {
        return Some(path.clone());
    }
    if let Some(dir) = &env.local_appdata {
        return Some(dir.join("spai").join("index.db"));
    }
    let home = env.home.as_ref()?;
    Some(home.join(".local/share/spai/index.db"))
}

impl Db {
    /// Opens the database, creating the folder, the file and the schema.
    pub fn open(path: &Path) -> Result<Db> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        conn.busy_timeout(BUSY_TIMEOUT).map_err(sql)?;
        conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0))
            .map_err(sql)?;
        let db = Db { conn };
        db.migrate()?;
        Ok(db)
    }

    /// Opens an existing database read-only; `None` when there is none yet
    /// (the file is missing or has no schema). Never creates or changes a file.
    pub fn open_existing(path: &Path) -> Result<Option<Db>> {
        if !path.is_file() {
            return Ok(None);
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        conn.busy_timeout(BUSY_TIMEOUT).map_err(sql)?;
        let db = Db { conn };
        match db.version()? {
            0 => Ok(None),
            v if v > SCHEMA_VERSION => Err(too_new(v)),
            _ => Ok(Some(db)),
        }
    }

    fn version(&self) -> Result<i64> {
        self.conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(sql)
    }

    fn migrate(&self) -> Result<()> {
        let version = self.version()?;
        if version > SCHEMA_VERSION {
            return Err(too_new(version));
        }
        if version < SCHEMA_VERSION {
            let tx = self.conn.unchecked_transaction().map_err(sql)?;
            if version < 1 {
                tx.execute_batch(SCHEMA_V1).map_err(sql)?;
            }
            if version < 2 {
                tx.execute_batch(SCHEMA_V2).map_err(sql)?;
            }
            tx.execute_batch(SCHEMA_V3).map_err(sql)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)
                .map_err(sql)?;
            tx.commit().map_err(sql)?;
        }
        Ok(())
    }
}

fn too_new(version: i64) -> String {
    format!("database has schema version {version}, this spai knows {SCHEMA_VERSION}")
}
