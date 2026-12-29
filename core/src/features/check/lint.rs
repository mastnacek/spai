//! Findings of one backlog: files, duplicate ids, dependencies, the index and
//! the database. The checks of a single record are in `record`.

use std::collections::{BTreeMap, HashMap};

use super::{Ctx, FIX_REINDEX, FIX_RENUMBER, Finding, Severity, index, record};
use crate::shared::infra::db::{Db, root_key};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, Stored};
use crate::shared::kernel::deps::{Graph, number};
use crate::shared::kernel::naming::id_from_file_name;

pub(super) fn project(p: &Project, ctx: &Ctx) -> Vec<Finding> {
    let name = p.name.as_str();
    let listing = match Backlog::at(&p.spai_dir).list() {
        Ok(l) => l,
        Err(e) => {
            return vec![
                Finding::new("backlog-unreadable", Severity::Error, e.to_string()).at(name, "", ""),
            ];
        }
    };
    let mut out = Vec::new();
    for (path, why) in &listing.errors {
        let file = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let message = format!("soubor nelze přečíst: {why}");
        out.push(Finding::new("file-unreadable", Severity::Error, message).at(name, &file, ""));
    }
    duplicates(name, &listing.records, &mut out);
    let graph = Graph::new(
        listing
            .records
            .iter()
            .map(|s| (s.file_name.as_str(), &s.record)),
    );
    for stored in &listing.records {
        record::lint(name, stored, &graph, &mut out);
    }
    out.extend(index::lint(name, &p.spai_dir, &listing.records));
    if let Some(db) = ctx.db {
        database(p, db, ctx.model, &listing.records, &mut out);
    }
    out.sort_by(|a, b| (&a.file, a.code, &a.message).cmp(&(&b.file, b.code, &b.message)));
    out
}

/// Id of a record file: from its name, else from its heading.
pub(super) fn id_of(stored: &Stored) -> String {
    id_from_file_name(&stored.file_name).unwrap_or_else(|| stored.record.id.clone())
}

fn duplicates(project: &str, records: &[Stored], out: &mut Vec<Finding>) {
    let mut groups: BTreeMap<u64, Vec<&Stored>> = BTreeMap::new();
    for s in records {
        if let Some(n) = number(&id_of(s)) {
            groups.entry(n).or_default().push(s);
        }
    }
    for group in groups.values().filter(|g| g.len() > 1) {
        let files: Vec<&str> = group.iter().map(|s| s.file_name.as_str()).collect();
        let message = format!(
            "duplicitní ID ({} soubory): {}",
            group.len(),
            files.join(", ")
        );
        out.push(
            Finding::new("duplicate-id", Severity::Error, message)
                .at(project, files[0], &id_of(group[0]))
                .fixed_by(FIX_RENUMBER),
        );
    }
}

/// Records and vectors the database lacks. A database that cannot be read is one warning.
fn database(p: &Project, db: &Db, model: &str, records: &[Stored], out: &mut Vec<Finding>) {
    let root = root_key(&p.root);
    let (texts, vectors) = match (db.record_texts(&root), db.vector_hashes(&root, model)) {
        (Ok(t), Ok(v)) => (t, v),
        (Err(e), _) | (_, Err(e)) => {
            out.push(Finding::new("db-unreadable", Severity::Warning, e).at(&p.name, "", ""));
            return;
        }
    };
    let vectors: HashMap<_, _> = vectors;
    for s in records {
        let (code, message) = if !texts.contains_key(&s.file_name) {
            ("db-record-missing", "záznam není v databázi")
        } else if !vectors.contains_key(&s.file_name) {
            ("db-vector-missing", "v databázi chybí vektor záznamu")
        } else {
            continue;
        };
        let finding = Finding::new(code, Severity::Warning, message);
        out.push(
            finding
                .at(&p.name, &s.file_name, &id_of(s))
                .fixed_by(FIX_REINDEX),
        );
    }
}
