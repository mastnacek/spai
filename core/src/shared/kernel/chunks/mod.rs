//! A record body cut into the pieces the Czech display copy is made of.
//!
//! The SPAI line (the title has its own Czech form) and the `## Log` and
//! `## Původní znění` sections are never translated. The rest is cut into
//! lines that are kept as they are (blank lines, code blocks, tables, rules)
//! and text with its markdown marker (`## `, `- [ ] `, `> `) split off, so that
//! headings, list items and checkboxes come back exactly as they were.
//! Pure text work.

#[cfg(test)]
mod tests;

use crate::shared::kernel::record::line_def;

/// Sections that stay as written.
pub const VERBATIM_HEADINGS: [&str; 2] = ["## Log", "## Původní znění"];

/// A body in three parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    /// The SPAI line, when the body starts with one.
    pub first: Option<String>,
    /// What is translated: the body without the SPAI line and the verbatim sections.
    pub text: String,
    /// The verbatim sections, separated by a blank line.
    pub tail: String,
}

/// One piece of [`Parts::text`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unit {
    /// A line that stays as it is.
    Keep(String),
    /// Text to translate; `prefix` (marker, indent) goes back in front of the translation.
    Text { prefix: String, text: String },
}

fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

/// Cuts the body into [`Parts`].
pub fn partition(body: &str) -> Parts {
    let body = body.replace("\r\n", "\n");
    let mut rest: Vec<&str> = Vec::new();
    let mut sections: Vec<Vec<&str>> = Vec::new();
    let (mut fenced, mut inside) = (false, false);
    for line in body.lines() {
        if !fenced && line.starts_with("## ") {
            inside = VERBATIM_HEADINGS.contains(&line.trim_end());
            if inside {
                sections.push(Vec::new());
            }
        }
        if inside {
            if let Some(section) = sections.last_mut() {
                section.push(line);
            }
        } else {
            rest.push(line);
        }
        if is_fence(line) {
            fenced = !fenced;
        }
    }
    let first = line_def(&body).and_then(|_| {
        let at = rest.iter().position(|l| !l.trim().is_empty())?;
        Some(rest.remove(at).to_string())
    });
    let tail: Vec<String> = sections
        .iter()
        .map(|s| s.join("\n").trim_end().to_string())
        .collect();
    Parts {
        first,
        text: rest.join("\n").trim().to_string(),
        tail: tail.join("\n\n"),
    }
}

/// Length of a list marker (`- `, `* `, `+ `, `1. `, `1) `) and of a checkbox after it.
fn list_marker(t: &str) -> Option<usize> {
    let bullet = ["- ", "* ", "+ "].iter().any(|b| t.starts_with(b));
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    let numbered = digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") "));
    let len = if bullet {
        2
    } else if numbered {
        digits + 2
    } else {
        return None;
    };
    let boxed = ["[ ] ", "[x] ", "[X] "]
        .iter()
        .any(|c| t[len..].starts_with(c));
    Some(if boxed { len + 4 } else { len })
}

/// Length of the marker at the start of a line (indent included); 0 for plain text.
fn marker_len(line: &str) -> usize {
    let indent = line.len() - line.trim_start().len();
    let t = &line[indent..];
    let hashes = t.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
        return indent + hashes + 1;
    }
    if t.starts_with("> ") {
        return indent + 2;
    }
    list_marker(t).map_or(indent, |n| indent + n)
}

/// Cuts [`Parts::text`] into units, line by line; consecutive plain lines are one unit.
pub fn split(text: &str) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        let fence = is_fence(line);
        if fence {
            fenced = !fenced;
        }
        let cut = marker_len(line);
        let rest = line[cut..].trim_end();
        let keep = fence
            || fenced
            || line.trim_start().starts_with('|')
            || !rest.chars().any(char::is_alphabetic);
        if keep {
            units.push(Unit::Keep(line.to_string()));
            continue;
        }
        if cut == 0
            && let Some(Unit::Text { prefix, text }) = units.last_mut()
            && prefix.is_empty()
        {
            text.push('\n');
            text.push_str(rest);
            continue;
        }
        units.push(Unit::Text {
            prefix: line[..cut].to_string(),
            text: rest.to_string(),
        });
    }
    units
}

/// How many units are text, i.e. how many translations a body needs.
pub fn text_units(units: &[Unit]) -> usize {
    units
        .iter()
        .filter(|u| matches!(u, Unit::Text { .. }))
        .count()
}
