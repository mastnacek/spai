//! Dependencies between the records of one backlog (`blocked_by`): which
//! blockers are still open and whether a new one would close a cycle. Pure:
//! the records come in as parameters.

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use super::model::Status;
use super::naming::id_from_file_name;
use super::record::SpaiRecord;

/// Number in `SPAI-7`, `spai-007` or `7`; `None` for anything else.
pub fn number(id: &str) -> Option<u64> {
    let id = id.trim();
    let digits = match id.get(..5) {
        Some(head) if head.eq_ignore_ascii_case("SPAI-") => &id[5..],
        _ => id,
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// A blocker is resolved when its record is done or cancelled.
pub fn is_resolved(status: &Status) -> bool {
    matches!(status, Status::Done | Status::Cancelled)
}

/// The blockers of one record, split by what they are now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blockers {
    /// Records that are not done or cancelled yet.
    pub open: Vec<String>,
    /// Ids without a record (deleted); they count as resolved.
    pub missing: Vec<String>,
}

/// Status and blockers of every record of a backlog, by id number.
#[derive(Debug, Default)]
pub struct Graph {
    nodes: HashMap<u64, (bool, Vec<String>)>,
}

impl Graph {
    /// `(file name, record)` pairs; the id is the record's, else the file name's.
    pub fn new<'a>(records: impl IntoIterator<Item = (&'a str, &'a SpaiRecord)>) -> Graph {
        let mut nodes = HashMap::new();
        for (file, r) in records {
            let id = if r.id.is_empty() {
                id_from_file_name(file).unwrap_or_default()
            } else {
                r.id.clone()
            };
            if let Some(n) = number(&id) {
                nodes.insert(n, (is_resolved(&r.status), r.blocked_by.clone()));
            }
        }
        Graph { nodes }
    }

    /// Open and missing ones among `blocked_by`, in the given order.
    pub fn blockers(&self, blocked_by: &[String]) -> Blockers {
        let mut out = Blockers::default();
        for id in blocked_by {
            match number(id).and_then(|n| self.nodes.get(&n)) {
                Some((true, _)) => {}
                Some((false, _)) => out.open.push(id.clone()),
                None => out.missing.push(id.clone()),
            }
        }
        out
    }

    /// True when `from` is blocked by `target`, directly or through other records.
    pub fn depends_on(&self, from: u64, target: u64) -> bool {
        let mut seen = HashSet::new();
        let mut todo = vec![from];
        while let Some(n) = todo.pop() {
            if !seen.insert(n) {
                continue;
            }
            for b in self.nodes.get(&n).map_or(&[][..], |(_, b)| b) {
                match number(b) {
                    Some(m) if m == target => return true,
                    Some(m) => todo.push(m),
                    None => {}
                }
            }
        }
        false
    }
}
