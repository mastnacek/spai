//! `spai projects`: which backlogs exist, how many records, how many have a vector.

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use serde::Serialize;

use crate::shared::infra::db::{Db, root_key};
use crate::shared::infra::projects::Listed;
use crate::shared::infra::store::Backlog;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub name: String,
    pub path: String,
    pub records: usize,
    /// Records that have a vector of the configured model in the database.
    pub with_vector: usize,
    /// The same number under the name of the design (`with_vector` stays for the sidebar).
    pub vectors: usize,
    /// Which sources know the project: `cwd`, `pi-cache`, `db`, `scan`.
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub projects: Vec<Row>,
    /// Time of the last own scan (local time); none while there was no scan.
    pub scanned_at: Option<String>,
    pub scan_ms: Option<u64>,
}

/// Reads only; unreadable files count as nothing, a missing database as no vectors.
pub fn run(projects: &[Listed], db: Option<&Db>, model: &str) -> Result<Report, String> {
    let mut rows = Vec::new();
    for listed in projects {
        let p = &listed.project;
        let names: Vec<String> = Backlog::at(&p.spai_dir)
            .list()
            .map(|l| l.records.into_iter().map(|r| r.file_name).collect())
            .unwrap_or_default();
        let vectors: HashMap<String, String> = match db {
            Some(db) => db.vector_hashes(&root_key(&p.root), model)?,
            None => HashMap::new(),
        };
        let with_vector = names.iter().filter(|n| vectors.contains_key(*n)).count();
        rows.push(Row {
            name: p.name.clone(),
            path: root_key(&p.root),
            records: names.len(),
            with_vector,
            vectors: with_vector,
            sources: listed.sources.clone(),
        });
    }
    Ok(Report {
        projects: rows,
        scanned_at: None,
        scan_ms: None,
    })
}
