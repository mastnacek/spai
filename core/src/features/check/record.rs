//! The checks of one record file: heading, frontmatter, status, symbol, SPAI
//! line, dependencies and what `reindex` has not done yet.

use std::collections::HashMap;
use std::fs;

use super::lint::id_of;
use super::{FIX_REINDEX, FIX_SELF, Finding, Severity};
use crate::shared::infra::store::Stored;
use crate::shared::kernel::deps::{Graph, number};
use crate::shared::kernel::model::{NoteType, Status};
use crate::shared::kernel::naming::{id_from_file_name, title_from_file_name};
use crate::shared::kernel::record::{has_symbol_line, line_def};
use crate::shared::kernel::syntax::def_for_status;

/// Top-level keys of the frontmatter with unquoted values; `None` without a frontmatter block.
fn frontmatter_keys(text: &str) -> Option<HashMap<String, String>> {
    let rest = text
        .strip_prefix("---\r\n")
        .or_else(|| text.strip_prefix("---\n"))?;
    let mut keys = HashMap::new();
    for line in rest.lines() {
        if line.trim() == "---" {
            return Some(keys);
        }
        if line.starts_with([' ', '\t']) {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim();
            let value = ['"', '\'']
                .iter()
                .find_map(|q| value.strip_prefix(*q).and_then(|v| v.strip_suffix(*q)))
                .unwrap_or(value);
            keys.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    None
}

pub(super) fn lint(project: &str, stored: &Stored, graph: &Graph, out: &mut Vec<Finding>) {
    let r = &stored.record;
    let id = id_of(stored);
    let mut add = |f: Finding| out.push(f.at(project, &stored.file_name, &id));

    match (id_from_file_name(&stored.file_name), r.id.is_empty()) {
        (None, _) => add(Finding::new(
            "id-mismatch",
            Severity::Error,
            "název souboru neobsahuje ID",
        )),
        (Some(_), true) => add(Finding::new(
            "id-mismatch",
            Severity::Error,
            "soubor nemá nadpis „# SPAI-NNN: …“",
        )),
        (Some(name_id), false) if number(&name_id) != number(&r.id) => {
            let message = format!(
                "ID v názvu souboru ({name_id}) se liší od nadpisu ({})",
                r.id
            );
            add(Finding::new("id-mismatch", Severity::Error, message));
        }
        _ => {}
    }

    let keys = fs::read_to_string(&stored.path)
        .ok()
        .map(|t| frontmatter_keys(&t));
    let mut broken = false;
    // The repair rewrites the file, so it needs a whole frontmatter; a missing
    // title alone does not stop it (the heading or the file name gives one).
    let mut fix_blocked = false;
    let mut status_bad = false;
    match &keys {
        Some(None) => {
            broken = true;
            fix_blocked = true;
            status_bad = true;
            add(Finding::new(
                "frontmatter-missing",
                Severity::Error,
                "chybí frontmatter",
            ));
        }
        Some(Some(keys)) => {
            for key in ["type", "title", "status"] {
                let message = match keys.get(key) {
                    None => format!("chybí klíč `{key}`"),
                    Some(v) if v.is_empty() => format!("klíč `{key}` je prázdný"),
                    Some(_) => continue,
                };
                broken = true;
                fix_blocked |= key != "title";
                status_bad |= key == "status";
                add(Finding::new("key-missing", Severity::Error, message));
            }
        }
        None => {}
    }

    if let NoteType::Other(t) = &r.kind
        && !broken
        && !t.is_empty()
    {
        add(Finding::new(
            "type-unknown",
            Severity::Warning,
            format!("neznámý typ „{t}“"),
        ));
    }
    if !status_bad {
        let title_ok =
            !r.title.trim().is_empty() || title_from_file_name(&stored.file_name).is_some();
        status_lint(r, !fix_blocked, title_ok, &mut add);
    }

    for missing in graph.blockers(&r.blocked_by).missing {
        let message = format!("blocked_by odkazuje na neexistující {missing}");
        add(Finding::new("blocked-missing", Severity::Error, message));
    }
    if number(&id).is_some_and(|n| !r.blocked_by.is_empty() && graph.depends_on(n, n)) {
        add(Finding::new(
            "blocked-cycle",
            Severity::Error,
            "blocked_by tvoří cyklus",
        ));
    }

    if r.lang.as_deref() == Some("en") && r.title_cs.is_none() {
        let finding = Finding::new(
            "title-cs-missing",
            Severity::Warning,
            "anglický záznam nemá title_cs",
        );
        add(finding.fixed_by(FIX_REINDEX));
    }
    if !r.pending.is_empty() {
        let message = format!("zbývá zpracovat (pending): {}", r.pending.join(", "));
        add(Finding::new("pending-left", Severity::Warning, message).fixed_by(FIX_REINDEX));
    }
}

/// Status, symbol and SPAI line; `fixable` when the frontmatter is whole,
/// `title_ok` when a missing line can be built (a title, a heading or a file name slug).
fn status_lint(
    r: &crate::shared::kernel::record::SpaiRecord,
    fixable: bool,
    title_ok: bool,
    add: &mut impl FnMut(Finding),
) {
    let Status::Other(s) = &r.status else {
        let Some(def) = def_for_status(&r.status) else {
            return;
        };
        let fixed = |f: Finding| if fixable { f.fixed_by(FIX_SELF) } else { f };
        let status = r.status.as_str();
        if r.symbol != def.symbol {
            let message = format!(
                "spai_symbol „{}“ neodpovídá stavu {status} (čeká „{}“)",
                r.symbol, def.symbol
            );
            add(fixed(Finding::new(
                "symbol-mismatch",
                Severity::Error,
                message,
            )));
        }
        match line_def(&r.body) {
            None if title_ok => add(fixed(Finding::new(
                "spai-line-missing",
                Severity::Error,
                "tělo nemá řádek SPAI",
            ))),
            None => add(Finding::new(
                "spai-line-missing",
                Severity::Error,
                "tělo nemá řádek SPAI a nejde sestavit: chybí titulek, nadpis i název souboru",
            )),
            Some(line) if line.status != r.status => {
                let message = format!(
                    "řádek SPAI začíná „{}“, stav {status} čeká „{}“",
                    line.prefix, def.prefix
                );
                add(fixed(Finding::new(
                    "spai-line-prefix",
                    Severity::Error,
                    message,
                )));
            }
            Some(_) => {}
        }
        return;
    };
    add(Finding::new(
        "status-unknown",
        Severity::Warning,
        format!("neznámý stav „{s}“"),
    ));
    // The sidebar writes its own symbol (`% title`) for a status SPAI has no
    // prefix for: that is the line, not a missing one.
    if line_def(&r.body).is_none() && !has_symbol_line(r) {
        let message =
            format!("tělo nemá řádek SPAI; stav „{s}“ nemá prefix SPAI, --fix řádek nesestaví");
        add(Finding::new("spai-line-missing", Severity::Error, message));
    }
}
