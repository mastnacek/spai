//! Writing the backlog: new records, changes, the index. Every write holds the lock.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::lock::Lock;
use super::read::{find, list, name_number, record_names};
use super::{Backlog, INDEX_FILE, Result, StoreError, Stored, io};
use crate::shared::kernel::index::{Index, IndexEntry};
use crate::shared::kernel::naming::{
    file_name, id_from_file_name, last_id, next_id, record_file_name,
};
use crate::shared::kernel::record::{SpaiRecord, format_markdown};

const MAX_ID_ATTEMPTS: usize = 100;

/// A record just written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    pub id: String,
    pub path: PathBuf,
}

/// Outcome of an index rebuild.
#[derive(Debug, Default)]
pub struct IndexReport {
    /// Rows written to `.index.json`.
    pub entries: usize,
    /// Record files that could not be read and are not in the index.
    pub errors: Vec<(PathBuf, String)>,
}

/// Runs inside the backlog lock around a write (see [`Backlog::create_guarded`]).
pub(super) struct Guard<'a> {
    /// Asked after the lock is taken: `false` writes nothing.
    pub before: &'a mut dyn FnMut() -> bool,
    /// Called with the new record, lock still held.
    pub after: &'a mut dyn FnMut(&Created),
}

pub(super) fn create(
    backlog: &Backlog,
    record: SpaiRecord,
    today: &str,
    now: &str,
    // Called between choosing the id and writing the file; tests use it to
    // play a foreign writer.
    hook: &mut dyn FnMut(&str, &Path),
    guard: Guard,
) -> Result<Option<Created>> {
    let _lock = Lock::acquire(backlog)?;
    if !(guard.before)() {
        return Ok(None);
    }
    create_locked(backlog, record, today, now, hook, guard.after)
}

fn create_locked(
    backlog: &Backlog,
    mut record: SpaiRecord,
    today: &str,
    now: &str,
    hook: &mut dyn FnMut(&str, &Path),
    after: &mut dyn FnMut(&Created),
) -> Result<Option<Created>> {
    let dir = backlog.dir();
    if record.timestamp.is_empty() {
        record.timestamp = now.to_string();
    }
    for _ in 0..MAX_ID_ATTEMPTS {
        let names = record_names(dir)?;
        let id = next_id(&index_ids(dir), &names);
        let path = dir.join(record_file_name(today, &id, &record.title));
        hook(&id, dir);
        record.id = id.clone();
        let text = format_markdown(&record);
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            // A foreign writer took this file name meanwhile: take the next id.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(io(&path, e)),
        };
        if let Err(e) = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
        {
            drop(file);
            let _ = fs::remove_file(&path); // our own half-written file
            return Err(io(&path, e));
        }
        drop(file);
        // A foreign writer may have taken the same id under another slug
        // (no create_new collision). Then ours is the one to withdraw.
        let own = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let number = name_number(&file_name(today, &id, ""));
        let clash = record_names(dir)?
            .iter()
            .any(|n| Some(n) != own.as_ref() && name_number(n) == number);
        if clash {
            fs::remove_file(&path).map_err(|e| io(&path, e))?; // only our own file
            continue;
        }
        rebuild_locked(dir, now)?;
        let created = Created { id, path };
        after(&created);
        return Ok(Some(created));
    }
    Err(StoreError::IdExhausted)
}

pub(super) fn update<F>(backlog: &Backlog, id_or_path: &str, now: &str, edit: F) -> Result<Stored>
where
    F: FnOnce(&mut SpaiRecord) -> std::result::Result<(), String>,
{
    let _lock = Lock::acquire(backlog)?;
    let dir = backlog.dir();
    let mut stored = find(dir, id_or_path)?;
    edit(&mut stored.record).map_err(StoreError::Edit)?;
    atomic_write(&stored.path, &format_markdown(&stored.record))?;
    rebuild_locked(dir, now)?;
    Ok(stored)
}

/// Like [`update`], and `edit` also sees every record of the backlog (the
/// edited one included, as it was before), read under the lock.
pub(super) fn update_with<F>(
    backlog: &Backlog,
    id_or_path: &str,
    now: &str,
    edit: F,
) -> Result<Stored>
where
    F: FnOnce(&mut SpaiRecord, &[Stored]) -> std::result::Result<(), String>,
{
    let _lock = Lock::acquire(backlog)?;
    let dir = backlog.dir();
    let mut stored = find(dir, id_or_path)?;
    let all = list(dir)?;
    edit(&mut stored.record, &all.records).map_err(StoreError::Edit)?;
    atomic_write(&stored.path, &format_markdown(&stored.record))?;
    rebuild_locked(dir, now)?;
    Ok(stored)
}

/// Removes the record file and rebuilds the index (its `lastId` keeps the id
/// from being reused). `under_lock` runs afterwards with the lock still held.
pub(super) fn delete(
    backlog: &Backlog,
    id_or_path: &str,
    now: &str,
    under_lock: &mut dyn FnMut(&Stored),
) -> Result<Stored> {
    let _lock = Lock::acquire(backlog)?;
    let dir = backlog.dir();
    let stored = find(dir, id_or_path)?;
    fs::remove_file(&stored.path).map_err(|e| io(&stored.path, e))?;
    rebuild_locked(dir, now)?;
    under_lock(&stored);
    Ok(stored)
}

pub(super) fn rebuild_index(backlog: &Backlog, now: &str) -> Result<IndexReport> {
    let _lock = Lock::acquire(backlog)?;
    rebuild_locked(backlog.dir(), now)
}

/// The existing index; `None` when it is missing or broken.
fn read_index(dir: &Path) -> Option<Index> {
    fs::read_to_string(dir.join(INDEX_FILE))
        .ok()
        .and_then(|t| Index::from_json(&t).ok())
}

/// Ids the existing index knows, its `lastId` too (empty when it is missing or broken).
pub(super) fn index_ids(dir: &Path) -> Vec<String> {
    read_index(dir).as_ref().map(Index::ids).unwrap_or_default()
}

/// The index is always rebuilt from the files, never patched; only what other
/// clients put in it (a higher `version`, unknown keys) is carried over.
pub(super) fn rebuild_locked(dir: &Path, now: &str) -> Result<IndexReport> {
    let listing = list(dir)?;
    let old = read_index(dir);
    let mut index = Index::new(now);
    let ids: Vec<String> = old.iter().flat_map(Index::ids).collect();
    index.last_id = last_id(&ids, &record_names(dir)?);
    for stored in &listing.records {
        let mut entry = IndexEntry::from(&stored.record, &stored.file_name);
        if entry.id.is_empty() {
            entry.id = id_from_file_name(&stored.file_name).unwrap_or_default();
        }
        index.records.push(entry);
    }
    if let Some(old) = &old {
        index.inherit(old);
    }
    let text = index
        .to_json()
        .map_err(|e| StoreError::Index(e.to_string()))?;
    atomic_write(&dir.join(INDEX_FILE), &text)?;
    Ok(IndexReport {
        entries: index.records.len(),
        errors: listing.errors,
    })
}

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Temp file in the same folder, then rename over `path`.
pub(super) fn atomic_write(path: &Path, text: &str) -> Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".spai-tmp-{}-{seq}", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    result.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        io(path, e)
    })
}
