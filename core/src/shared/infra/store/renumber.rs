//! Giving a record file a new id (`spai renumber`): the file is renamed, its
//! heading and index row follow, and references in the same backlog are
//! updated only when there is no doubt which record they meant.

use std::collections::BTreeMap;
use std::fs;

use super::lock::Lock;
use super::read::{find, list, record_names};
use super::write::{atomic_write, index_ids, rebuild_locked};
use super::{Backlog, Result, StoreError, Stored, io};
use crate::shared::kernel::deps::number;
use crate::shared::kernel::naming::{id_from_file_name, next_id, rename_id};
use crate::shared::kernel::record::format_markdown;

/// A record file that got a new id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renumbered {
    pub old: Stored,
    pub new: Stored,
    /// References left alone because they may mean another record.
    pub warnings: Vec<String>,
}

/// Id of a record file: from its name, else from its heading.
fn id_of(s: &Stored) -> String {
    id_from_file_name(&s.file_name).unwrap_or_else(|| s.record.id.clone())
}

/// The record and the number of files that carry its id; refuses a record
/// whose id is unique unless `force`.
fn inspect(backlog: &Backlog, file: &str, force: bool) -> Result<(Stored, Vec<Stored>, usize)> {
    let old = find(backlog.dir(), file)?;
    let n = number(&id_of(&old))
        .ok_or_else(|| StoreError::Edit(format!("{} has no id", old.file_name)))?;
    let all = list(backlog.dir())?.records;
    let carriers = all.iter().filter(|s| number(&id_of(s)) == Some(n)).count();
    if carriers < 2 && !force {
        return Err(StoreError::NotDuplicated(id_of(&old)));
    }
    Ok((old, all, carriers))
}

pub(super) fn check(backlog: &Backlog, file: &str, force: bool) -> Result<Stored> {
    inspect(backlog, file, force).map(|(old, _, _)| old)
}

pub(super) fn next(backlog: &Backlog) -> Result<String> {
    let dir = backlog.dir();
    Ok(next_id(&index_ids(dir), &record_names(dir)?))
}

/// Files that share an id, by id number; each group sorted by file name.
pub(super) fn duplicate_groups(backlog: &Backlog) -> Result<Vec<Vec<Stored>>> {
    let mut groups: BTreeMap<u64, Vec<Stored>> = BTreeMap::new();
    for s in list(backlog.dir())?.records {
        if let Some(n) = number(&id_of(&s)) {
            groups.entry(n).or_default().push(s);
        }
    }
    Ok(groups.into_values().filter(|g| g.len() > 1).collect())
}

pub(super) fn renumber(
    backlog: &Backlog,
    file: &str,
    force: bool,
    now: &str,
    under_lock: &mut dyn FnMut(&Renumbered),
) -> Result<Renumbered> {
    let _lock = Lock::acquire(backlog)?;
    let dir = backlog.dir();
    let (old, all, carriers) = inspect(backlog, file, force)?;
    let old_id = id_of(&old);
    let n = number(&old_id).unwrap_or_default();
    let new_id = next(backlog)?;
    let new_name = rename_id(&old.file_name, &new_id)
        .ok_or_else(|| StoreError::Edit(format!("{} has no id", old.file_name)))?;
    let new_path = dir.join(&new_name);
    if new_path.exists() {
        return Err(StoreError::Edit(format!("{new_name} already exists")));
    }
    let mut record = old.record.clone();
    record.id = new_id.clone();
    for line in &mut record.extra {
        if let Some(rest) = line.strip_prefix("id:")
            && number(rest) == Some(n)
        {
            *line = format!("id: {new_id}");
        }
    }
    atomic_write(&new_path, &format_markdown(&record))?;
    if let Err(e) = fs::remove_file(&old.path) {
        let _ = fs::remove_file(&new_path); // our own new file
        return Err(io(&old.path, e));
    }
    let mut warnings = Vec::new();
    for other in all.iter().filter(|s| s.file_name != old.file_name) {
        if !other.record.blocked_by.iter().any(|b| number(b) == Some(n)) {
            continue;
        }
        if carriers == 1 {
            let mut rec = other.record.clone();
            for b in rec.blocked_by.iter_mut().filter(|b| number(b) == Some(n)) {
                *b = new_id.clone();
            }
            atomic_write(&other.path, &format_markdown(&rec))?;
        } else {
            warnings.push(format!(
                "{} has blocked_by {old_id}: left as it is, it may mean any of {carriers} records",
                other.file_name
            ));
        }
    }
    rebuild_locked(dir, now)?;
    let done = Renumbered {
        new: Stored {
            path: new_path,
            file_name: new_name,
            record,
        },
        old,
        warnings,
    };
    under_lock(&done);
    Ok(done)
}
