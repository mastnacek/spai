//! The Czech bodies phase of a reindex: the display copy of each body is
//! made when it is missing or the English text changed (or always with
//! `--retranslate`).

use std::collections::HashMap;

use super::ProjectReport;
use crate::shared::infra::czech_body;
use crate::shared::infra::db::Db;
use crate::shared::infra::openrouter::Llm;
use crate::shared::infra::store::Stored;

/// File name → hash of the text behind the stored copy.
pub(super) fn hashes(db: Option<&Db>, root: &str) -> Result<HashMap<String, String>, String> {
    db.map_or_else(|| Ok(HashMap::new()), |db| db.body_hashes(root))
}

/// Counts the bodies that need a copy and the translations they cost.
pub(super) fn tally(
    report: &mut ProjectReport,
    records: &[Stored],
    known: &HashMap<String, String>,
    all: bool,
) {
    for stored in records {
        if let Some(plan) = czech_body::plan(&stored.record.body)
            && (all || known.get(&stored.file_name) != Some(&plan.hash))
        {
            report.bodies_to_translate += 1;
            report.body_calls += plan.calls;
        }
    }
}

/// Makes the copies; a body that fails is reported and left as it was.
pub(super) fn run(
    records: &[Stored],
    (db, llm): (&Db, &dyn Llm),
    (root, all): (&str, bool),
    report: &mut ProjectReport,
) {
    for stored in records {
        match czech_body::refresh(db, llm, root, stored, all) {
            Ok(0) => {}
            Ok(_) => report.bodies_cs += 1,
            Err(e) => report.errors.push(format!("{}: {e}", stored.file_name)),
        }
    }
}
