//! `--retranslate`: the Czech titles of English records are made again with
//! the current prompt. A title the user wrote in Czech (the record keeps the
//! original under `## Původní znění`) is not a translation and stays.

use super::ProjectReport;
use super::files::english_like;
use crate::shared::capture::ORIGINAL_HEADING;
use crate::shared::infra::openrouter::{Lang, Llm};
use crate::shared::infra::store::{Backlog, Stored};
use crate::shared::kernel::record::SpaiRecord;

fn wanted(r: &SpaiRecord) -> bool {
    english_like(r) && r.title_cs.is_some() && !r.body.contains(ORIGINAL_HEADING)
}

/// Titles that would be translated again.
pub(super) fn count(records: &[Stored]) -> usize {
    records.iter().filter(|s| wanted(&s.record)).count()
}

/// Translates the titles again; what changed is written under the lock, only
/// if the file is still as it was read.
pub(super) fn titles(backlog: &Backlog, llm: &dyn Llm, now: &str, report: &mut ProjectReport) {
    let listing = match backlog.list() {
        Ok(l) => l,
        Err(e) => {
            report.errors.push(e.to_string());
            return;
        }
    };
    for stored in listing.records.iter().filter(|s| wanted(&s.record)) {
        let cs = match llm.translate(&stored.record.title, Lang::Cs) {
            Ok(t) if !t.trim().is_empty() => t.trim().to_string(),
            Ok(_) => {
                report
                    .errors
                    .push(format!("{}: empty translation to Czech", stored.file_name));
                continue;
            }
            Err(e) => {
                report.errors.push(format!("{}: {e}", stored.file_name));
                continue;
            }
        };
        if stored.record.title_cs.as_deref() == Some(cs.as_str()) {
            continue;
        }
        let path = stored.path.to_string_lossy();
        let written = backlog.update(&path, now, |rec| {
            if *rec != stored.record {
                return Err("the file changed meanwhile; next run".to_string());
            }
            rec.title_cs = Some(cs.clone());
            Ok(())
        });
        match written {
            Ok(_) => report.retranslated += 1,
            Err(e) => report.errors.push(format!("{}: {e}", stored.file_name)),
        }
    }
}
