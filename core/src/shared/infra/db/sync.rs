//! Brings the database row of a record that a command changed in its file up to date.

use std::path::Path;
use std::time::UNIX_EPOCH;

use super::{Db, RecordMeta, root_key};
use crate::shared::infra::store::Stored;
use crate::shared::infra::vectors::{text_hash, vector_text};

/// The record's row and full text; its English title, hash and vector stay.
pub fn sync_record(db: &Db, project_root: &Path, stored: &Stored, now: &str) -> Result<(), String> {
    let root = root_key(project_root);
    let r = &stored.record;
    let known = db.record_texts(&root)?.remove(&stored.file_name);
    let (title_en, hash) = match known {
        Some(k) => (k.title_en, k.text_hash),
        None => (
            (r.lang.as_deref() == Some("en")).then(|| r.title.clone()),
            text_hash(&vector_text(r.kind.as_str(), &r.title, &r.tags)),
        ),
    };
    let mtime = std::fs::metadata(&stored.path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    db.upsert_record(
        &RecordMeta {
            project_root: &root,
            file: &stored.file_name,
            title_en: title_en.as_deref(),
            text_hash: &hash,
            file_mtime: mtime,
            updated_at: now,
        },
        r,
    )
}
