//! The SPAI line of a record body (`? Title !high @2026-12-24 @project :tag:`),
//! the line pi-spai and the sidebar read the status from.

use super::SpaiRecord;
use crate::shared::kernel::syntax::{PrefixDef, def_for_status, match_prefix};

/// The SPAI line of `r`: prefix of its status, title, `!priority`, `@deadline`,
/// `@project` and `:tags:`.
pub fn spai_line(r: &SpaiRecord) -> String {
    let prefix = def_for_status(&r.status).map_or("- ", |d| d.prefix);
    let mut line = format!("{prefix}{}", r.title);
    if let Some(p) = &r.facets.priority {
        line += &format!(" !{p}");
    }
    if let Some(d) = &r.facets.deadline {
        line += &format!(" @{d}");
    }
    if let Some(p) = &r.facets.project {
        line += &format!(" @{p}");
    }
    if !r.tags.is_empty() {
        line += &format!(" :{}:", r.tags.join(":"));
    }
    line
}

/// `body` with the SPAI line in front: a blank line separates it from the rest.
pub fn with_spai_line(r: &SpaiRecord, body: &str) -> String {
    let line = spai_line(r);
    if body.trim().is_empty() {
        line
    } else {
        format!("{line}\n\n{}", body.trim_start())
    }
}

/// True for the first non-empty line when it is a SPAI line: it starts with a
/// prefix, and is not a heading or a checklist item.
fn is_spai_line(line: &str) -> bool {
    let Some(def) = match_prefix(line) else {
        return false;
    };
    let rest = &line[def.prefix.len()..];
    !["[ ]", "[x]", "[X]"].iter().any(|c| rest.starts_with(c))
}

/// The prefix row of the SPAI line of `body` (its first non-empty line); `None`
/// when the body has no SPAI line.
pub fn line_def(body: &str) -> Option<&'static PrefixDef> {
    let line = body
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .find(|l| !l.trim().is_empty())?;
    if is_spai_line(line) {
        match_prefix(line)
    } else {
        None
    }
}

/// True when the first non-empty line of the body starts with the record's own
/// symbol and a space (`% title`): the line a client writes for a status SPAI has
/// no prefix for (the sidebar's `fuckup`, `win`, …).
pub fn has_symbol_line(r: &SpaiRecord) -> bool {
    let first = r.body.lines().find(|l| !l.trim().is_empty());
    !r.symbol.is_empty()
        && first.is_some_and(|l| {
            l.starts_with(r.symbol.as_str()) && l[r.symbol.len()..].starts_with(' ')
        })
}

/// `body` with `old` (the title, right after the prefix of the SPAI line)
/// replaced by `new`; everything else stays. Unchanged when the first line is
/// not a SPAI line or does not start with `old`.
pub fn retitle_line(body: &str, old: &str, new: &str) -> String {
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let text = line.trim_end_matches(['\r', '\n']);
        if text.trim().is_empty() {
            offset += line.len();
            continue;
        }
        if !is_spai_line(text) {
            break;
        }
        let start = offset + match_prefix(text).map_or(0, |d| d.prefix.len());
        if body[start..].starts_with(old) {
            return format!("{}{new}{}", &body[..start], &body[start + old.len()..]);
        }
        break;
    }
    body.to_string()
}

/// `body` with the prefix of its SPAI line replaced by `prefix`; everything else
/// stays as it is. `None` when the body has no SPAI line (nothing to change).
pub fn retarget_line(body: &str, prefix: &str) -> Option<String> {
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let text = line.trim_end_matches(['\r', '\n']);
        if text.trim().is_empty() {
            offset += line.len();
            continue;
        }
        if !is_spai_line(text) {
            return None;
        }
        let old = match_prefix(text)?.prefix.len();
        return Some(format!(
            "{}{prefix}{}",
            &body[..offset],
            &body[offset + old..]
        ));
    }
    None
}
