//! After the file is written: its row, full text and vector in the database.
//! The vector computed for the comparison is stored as it is.

use std::time::UNIX_EPOCH;

use crate::shared::capture::Capture;
use crate::shared::infra::db::{Db, RecordMeta, root_key};
use crate::shared::infra::openrouter::Llm;
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::Backlog;

/// The Czech display copy of the body of a new record, made after the lock is gone.
pub(super) fn czech_body(
    (db, llm): (&Db, &dyn Llm),
    backlog: &Backlog,
    id: &str,
    project: &Project,
) -> Result<Vec<String>, String> {
    let stored = backlog.find(id).map_err(|e| e.to_string())?;
    crate::shared::infra::czech_body::refresh_report(
        db,
        llm,
        &root_key(&project.root),
        &stored,
        false,
    )
    .map(|r| r.english)
}

pub(super) fn persist(
    db: &Db,
    backlog: &Backlog,
    id: &str,
    cap: &Capture,
    project: &Project,
    now: &str,
) -> Result<(), String> {
    let stored = backlog.find(id).map_err(|e| e.to_string())?;
    let root = root_key(&project.root);
    let mtime = std::fs::metadata(&stored.path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let meta = RecordMeta {
        project_root: &root,
        file: &stored.file_name,
        title_en: cap.title_en.as_deref(),
        text_hash: &cap.hash,
        file_mtime: mtime,
        updated_at: now,
    };
    db.upsert_record(&meta, &stored.record)?;
    if let (Some(vector), Some(model)) = (&cap.vector, &cap.model) {
        db.upsert_vector(&root, &stored.file_name, model, vector, &cap.hash)?;
    }
    Ok(())
}
