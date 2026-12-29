//! `.index.json` — the derived cache of a backlog, same shape as pi-spai writes.

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::record::SpaiRecord;
use super::syntax::{parse_subtasks, progress};

/// Progress of the `## Plán` checklist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steps {
    pub done: u32,
    pub total: u32,
}

/// One record in the index. Keys are camelCase, empty optionals are omitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database_path: Option<String>,
    /// Absent when the record has no plan checklist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Steps>,
    /// Ids that block the record; absent when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_by: Vec<String>,
    /// Keys this version does not know, kept as another client wrote them.
    #[serde(flatten, default, skip_serializing_if = "Map::is_empty")]
    pub extra: Map<String, Value>,
}

impl IndexEntry {
    /// Index row of `record` stored in `file_name`.
    pub fn from(record: &SpaiRecord, file_name: &str) -> Self {
        let subtasks = parse_subtasks(&record.body);
        let (done, total) = progress(&subtasks);
        IndexEntry {
            id: record.id.clone(),
            title: record.title.clone(),
            kind: record.kind.as_str().to_string(),
            status: record.status.as_str().to_string(),
            symbol: record.symbol.clone(),
            timestamp: record.timestamp.clone(),
            tags: record.tags.clone(),
            priority: record.facets.priority.clone(),
            deadline: record.facets.deadline.clone(),
            project: record.facets.project.clone(),
            project_path: record.facets.project_path.clone(),
            file: file_name.to_string(),
            database_path: record
                .facets
                .extra_value("database_path")
                .map(str::to_string),
            steps: (total > 0).then_some(Steps { done, total }),
            blocked_by: record.blocked_by.clone(),
            extra: Map::new(),
        }
    }
}

/// The whole `.index.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    pub version: u32,
    /// `YYYY-MM-DD HH:MM:SS`.
    pub last_updated: String,
    /// Highest id ever used, kept after a delete so the id is never reused.
    /// Absent in indexes written by older clients.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,
    pub records: Vec<IndexEntry>,
    /// Top-level keys this version does not know.
    #[serde(flatten, default, skip_serializing_if = "Map::is_empty")]
    pub extra: Map<String, Value>,
}

impl Index {
    /// Empty index, version 1.
    pub fn new(last_updated: &str) -> Self {
        Index {
            version: 1,
            last_updated: last_updated.to_string(),
            last_id: None,
            records: Vec::new(),
            extra: Map::new(),
        }
    }

    /// `lastId` and the ids of the rows.
    pub fn ids(&self) -> Vec<String> {
        let rows = self.records.iter().map(|r| r.id.clone());
        self.last_id.iter().cloned().chain(rows).collect()
    }

    /// Takes over from the index being replaced what other clients wrote and
    /// this version does not know: a higher `version`, the unknown top-level
    /// keys and the unknown keys of each row (rows match by file name).
    pub fn inherit(&mut self, old: &Index) {
        self.version = self.version.max(old.version);
        self.extra = old.extra.clone();
        let rows: HashMap<&str, &IndexEntry> =
            old.records.iter().map(|r| (r.file.as_str(), r)).collect();
        for entry in &mut self.records {
            if let Some(row) = rows.get(entry.file.as_str()) {
                entry.extra = row.extra.clone();
            }
        }
    }

    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Two-space pretty JSON with a trailing newline, like `JSON.stringify(x, null, 2) + "\n"`.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }
}
