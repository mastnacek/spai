//! The `## Log` section of a record body and the `done_evidence` key: progress,
//! handoff and proof of done kept inside the record (`spai log`, `set --evidence`).
//! Pure text work; the time and the source come in as parameters.

#[cfg(test)]
mod tests;

use serde::Serialize;

/// Heading of the section; created once, at the end of the body.
pub const HEADING: &str = "## Log";
const EVIDENCE_KEY: &str = "done_evidence";

/// One parsed line of the log: `- YYYY-MM-DD HH:MM (<source>) <text>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogEntry {
    pub time: String,
    pub source: String,
    pub text: String,
}

/// `YYYY-MM-DD HH:MM` from `YYYY-MM-DD HH:MM:SS`.
pub fn minute(now: &str) -> &str {
    now.get(..16).unwrap_or(now)
}

fn clean_source(source: &str) -> String {
    let one_line = source.replace(')', " ");
    let joined = one_line.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.is_empty() {
        "spai".to_string()
    } else {
        joined
    }
}

/// The body with one more entry at the end of the log section (created when
/// missing). Everything else in the body stays as it is.
pub fn append(body: &str, now: &str, source: &str, text: &str) -> String {
    let mut entry = Vec::new();
    for (i, line) in text.trim().lines().enumerate() {
        let line = line.trim_end();
        if i == 0 {
            entry.push(format!(
                "- {} ({}) {line}",
                minute(now),
                clean_source(source)
            ));
        } else if line.is_empty() {
            entry.push(String::new());
        } else {
            entry.push(format!("  {line}"));
        }
    }
    let mut lines: Vec<String> = body.trim_end().lines().map(str::to_string).collect();
    match lines.iter().position(|l| l.trim_end() == HEADING) {
        None => {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(HEADING.to_string());
            lines.extend(entry);
        }
        Some(head) => {
            let end = lines[head + 1..]
                .iter()
                .position(|l| l.starts_with("## "))
                .map_or(lines.len(), |p| head + 1 + p);
            let mut at = end;
            while at > head + 1 && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            lines.splice(at..at, entry);
        }
    }
    lines.join("\n")
}

fn head(line: &str) -> Option<LogEntry> {
    let rest = line.strip_prefix("- ")?;
    let time = rest.get(..16)?;
    let b = time.as_bytes();
    let shaped = b.iter().enumerate().all(|(i, c)| match i {
        4 | 7 => *c == b'-',
        10 => *c == b' ',
        13 => *c == b':',
        _ => c.is_ascii_digit(),
    });
    if !shaped {
        return None;
    }
    let after = rest.get(16..)?.strip_prefix(" (")?;
    let (source, text) = after.split_once(')')?;
    Some(LogEntry {
        time: time.to_string(),
        source: source.to_string(),
        text: text.strip_prefix(' ').unwrap_or(text).to_string(),
    })
}

/// The entries of the log section in file order; empty without a section.
pub fn parse(body: &str) -> Vec<LogEntry> {
    let mut out: Vec<LogEntry> = Vec::new();
    let mut inside = false;
    let mut blanks = 0;
    for line in body.lines() {
        if line.trim_end() == HEADING {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if line.starts_with("## ") {
            break;
        }
        if let Some(entry) = head(line) {
            out.push(entry);
            blanks = 0;
        } else if line.trim().is_empty() {
            blanks += 1;
        } else if let (Some(cont), Some(last)) = (line.strip_prefix("  "), out.last_mut()) {
            last.text.push_str(&"\n".repeat(blanks + 1));
            last.text.push_str(cont);
            blanks = 0;
        } else {
            blanks = 0;
        }
    }
    out
}

/// The frontmatter line `done_evidence: "<text>"` (one line; line breaks become spaces).
fn evidence_line(evidence: &str) -> String {
    let one_line = evidence.split_whitespace().collect::<Vec<_>>().join(" ");
    let escaped = one_line.replace('\\', "\\\\").replace('"', "\\\"");
    format!("{EVIDENCE_KEY}: \"{escaped}\"")
}

/// Puts the key into the unknown frontmatter lines, replacing an earlier one.
pub fn set_evidence(extra: &mut Vec<String>, evidence: &str) {
    let line = evidence_line(evidence);
    match extra.iter().position(|l| l.starts_with("done_evidence:")) {
        Some(at) => extra[at] = line,
        None => extra.push(line),
    }
}

/// The text of the key, if the record has it.
pub fn evidence(extra: &[String]) -> Option<String> {
    let raw = extra
        .iter()
        .find_map(|l| l.strip_prefix("done_evidence:"))?
        .trim();
    let Some(inner) = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) else {
        return Some(raw.to_string());
    };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match (c, chars.clone().next()) {
            ('\\', Some(n @ ('\\' | '"'))) => {
                out.push(n);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    Some(out)
}
