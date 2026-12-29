//! The safe repairs of `--fix`, each under the store lock: the symbol and the
//! SPAI line follow the status, the index is rebuilt from the files. Nothing
//! else is touched.

use super::{FIX_SELF, Finding};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::Backlog;
use crate::shared::kernel::naming::title_from_file_name;
use crate::shared::kernel::record::{SpaiRecord, line_def, retarget_line, with_spai_line};
use crate::shared::kernel::syntax::def_for_status;

const RECORD_CODES: [&str; 3] = ["symbol-mismatch", "spai-line-missing", "spai-line-prefix"];

pub(super) fn apply(project: &Project, found: &[Finding], now: &str) {
    let backlog = Backlog::at(&project.spai_dir);
    let mut files: Vec<&str> = found
        .iter()
        .filter(|f| f.fix == Some(FIX_SELF) && RECORD_CODES.contains(&f.code))
        .map(|f| f.file.as_str())
        .collect();
    files.sort_unstable();
    files.dedup();
    for file in files {
        // A refused edit (nothing to change) leaves the file as it is.
        let _ = backlog.update(file, now, |r| repair(r, file));
    }
    if found
        .iter()
        .any(|f| f.code.starts_with("index-") || f.code == "last-id-low")
    {
        let _ = backlog.rebuild_index(now);
    }
}

fn repair(r: &mut SpaiRecord, file: &str) -> Result<(), String> {
    let def = def_for_status(&r.status).ok_or("status without a SPAI prefix")?;
    let mut changed = false;
    if r.symbol != def.symbol {
        r.symbol = def.symbol.to_string();
        changed = true;
    }
    match line_def(&r.body) {
        None => {
            // The title of the line: the title, else the heading (the parser
            // already took it), else the slug of the file name.
            if r.title.trim().is_empty() {
                r.title = title_from_file_name(file).ok_or("no title for the SPAI line")?;
            }
            r.body = with_spai_line(r, &r.body);
            changed = true;
        }
        Some(line) if line.status != r.status => {
            if let Some(body) = retarget_line(&r.body, def.prefix) {
                r.body = body;
                changed = true;
            }
        }
        Some(_) => {}
    }
    if changed {
        Ok(())
    } else {
        Err("nothing to fix".to_string())
    }
}
