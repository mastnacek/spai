//! `--after`: the ids a new record is blocked by, checked against the backlog.

use super::AddError;
use crate::shared::infra::store::{Backlog, StoreError};
use crate::shared::kernel::deps::number;
use crate::shared::kernel::naming::id_from_file_name;

/// The canonical ids of `after` (`SPAI-007`, `spai-7` or `7`), without
/// duplicates; an id with no record is an error.
pub(super) fn resolve(backlog: &Backlog, after: &[String]) -> Result<Vec<String>, AddError> {
    let mut ids: Vec<String> = Vec::new();
    for arg in after {
        if number(arg).is_none() {
            return Err(AddError::Usage(format!("--after: not a record id: {arg}")));
        }
        let stored = backlog.find(arg).map_err(|e| match e {
            StoreError::InvalidId(_) => AddError::Usage(format!("--after: {e}")),
            other => AddError::Failed(format!("--after: {other}")),
        })?;
        let id = if stored.record.id.is_empty() {
            id_from_file_name(&stored.file_name).unwrap_or_default()
        } else {
            stored.record.id
        };
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}
