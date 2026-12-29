//! `.index.json` against the files: rows missing, extra or different, `lastId`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::lint::id_of;
use super::{FIX_SELF, Finding, Severity};
use crate::shared::infra::store::{INDEX_FILE, Stored};
use crate::shared::kernel::deps::number;
use crate::shared::kernel::index::Index;
use crate::shared::kernel::naming::id_from_file_name;

pub(super) fn lint(project: &str, dir: &Path, records: &[Stored]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut add = |code: &'static str, file: &str, id: &str, message: String| {
        let finding = Finding::new(code, Severity::Error, message);
        out.push(finding.at(project, file, id).fixed_by(FIX_SELF));
    };
    let index = match fs::read_to_string(dir.join(INDEX_FILE)) {
        Ok(text) => match Index::from_json(&text) {
            Ok(index) => index,
            Err(e) => {
                add(
                    "index-invalid",
                    INDEX_FILE,
                    "",
                    format!(".index.json nelze přečíst: {e}"),
                );
                return out;
            }
        },
        Err(_) if records.is_empty() => return out,
        Err(_) => {
            add(
                "index-missing",
                INDEX_FILE,
                "",
                ".index.json chybí".to_string(),
            );
            return out;
        }
    };
    let rows: HashMap<&str, _> = index.records.iter().map(|r| (r.file.as_str(), r)).collect();
    for s in records {
        let id = id_of(s);
        let r = &s.record;
        match rows.get(s.file_name.as_str()) {
            None => add(
                "index-row-missing",
                &s.file_name,
                &id,
                "záznam není v .index.json".to_string(),
            ),
            Some(row) if row.status != r.status.as_str() || row.title != r.title => {
                let message = format!(
                    "řádek indexu (stav „{}“, titulek „{}“) se liší od souboru (stav „{}“, titulek „{}“)",
                    row.status,
                    row.title,
                    r.status.as_str(),
                    r.title
                );
                add("index-row-differs", &s.file_name, &id, message);
            }
            Some(_) => {}
        }
    }
    for row in &index.records {
        if !records.iter().any(|s| s.file_name == row.file) {
            add(
                "index-row-extra",
                &row.file,
                &row.id,
                "řádek indexu nemá soubor".to_string(),
            );
        }
    }
    // Ids of the file names only, as the rebuild counts them: a heading that
    // disagrees with its file name is `id-mismatch`, not a stale `lastId`.
    let highest = records
        .iter()
        .filter_map(|s| number(&id_from_file_name(&s.file_name)?))
        .max();
    if let (Some(last), Some(highest)) = (index.last_id.as_deref().and_then(number), highest)
        && last < highest
    {
        let message = format!("lastId je nižší než nejvyšší ID (SPAI-{highest:03})");
        add("last-id-low", INDEX_FILE, "", message);
    }
    out
}
