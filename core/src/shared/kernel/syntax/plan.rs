//! The step checklist of the `## Plán` section (`parseSubtasks` of pi-spai).

use super::text::{is_space, trim};

/// One `- [ ]` / `- [x]` line of the plan section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtask {
    /// Zero-based line index in the parsed text.
    pub line_index: usize,
    pub done: bool,
    pub text: String,
}

/// `^##\s+(pl[aá]n|kroky)(\s|$)` case-insensitively, on a line that starts with `## `.
fn is_plan_heading(line: &str) -> bool {
    let rest = trim_start_spaces(&line[2..]).to_lowercase();
    ["plán", "plan", "kroky"].iter().any(|name| {
        rest.strip_prefix(name)
            .is_some_and(|after| after.chars().next().is_none_or(is_space))
    })
}

fn trim_start_spaces(s: &str) -> &str {
    s.trim_start_matches(is_space)
}

/// `^[-*]\s+\[([ xX])\]\s+(.*)$` on a trimmed line → (done, text).
fn checkbox(line: &str) -> Option<(bool, String)> {
    if line.contains(['\r', '\u{2028}', '\u{2029}']) {
        return None; // `.` of the JS regex does not match these
    }
    let rest = line.strip_prefix(['-', '*'])?;
    let rest = rest.strip_prefix(is_space)?.trim_start_matches(is_space);
    let mut chars = rest.strip_prefix('[')?.chars();
    let mark = chars.next()?;
    let rest = chars.as_str().strip_prefix(']')?;
    let text = rest.strip_prefix(is_space)?;
    matches!(mark, ' ' | 'x' | 'X').then(|| (mark != ' ', trim(text).to_string()))
}

/// Checklist items of the plan section: `## Plán`, `## Plan` or `## Kroky`
/// opens it, the next `## ` heading closes it. Nothing outside counts.
pub fn parse_subtasks(text: &str) -> Vec<Subtask> {
    let mut subtasks = Vec::new();
    let mut in_plan = false;
    for (i, raw) in text.split('\n').enumerate() {
        let line = trim(raw);
        if line.starts_with("## ") {
            in_plan = is_plan_heading(line);
            continue;
        }
        if !in_plan {
            continue;
        }
        if let Some((done, text)) = checkbox(line) {
            subtasks.push(Subtask {
                line_index: i,
                done,
                text,
            });
        }
    }
    subtasks
}

/// `(done, total)` of a checklist.
pub fn progress(subtasks: &[Subtask]) -> (u32, u32) {
    let done = subtasks.iter().filter(|s| s.done).count();
    (done as u32, subtasks.len() as u32)
}
