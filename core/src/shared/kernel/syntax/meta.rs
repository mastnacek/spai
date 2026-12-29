//! Inline metadata: `!priority`, `@deadline`, `@project`, `:tags:`.
//!
//! Each extractor mirrors one regex of pi-spai (`src/spai.ts`), see
//! `skills/spai-tasks/references/syntax.md`. Only the first priority, deadline
//! and project match is consumed; every tag block is.

use super::text::{boundary_at, collapse_spaces, find_token, replace_with_space, trim};
use crate::shared::kernel::model::Priority;

/// Result of [`parse_inline_meta`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InlineMeta {
    pub priority: Option<Priority>,
    /// `YYYY-MM-DD`.
    pub deadline: Option<String>,
    /// Raw project token: a name or a path, quotes removed. Not resolved
    /// against the disk (see [`project_leaf`]).
    pub project: Option<String>,
    pub tags: Vec<String>,
    /// Text with all consumed tokens removed.
    pub clean_body: String,
}

/// Runs the extractors in the order of pi-spai's code: priority, deadline,
/// project, tags. `current_year` completes `@DD.MM.` (the kernel reads no clock).
pub fn parse_inline_meta(text: &str, current_year: i32) -> InlineMeta {
    let (priority, text) = extract_priority(text);
    let (deadline, text) = extract_deadline(&text, current_year);
    let (project, text) = extract_project(&text);
    let (tags, clean_body) = extract_tags(&text);
    InlineMeta {
        priority,
        deadline,
        project,
        tags,
        clean_body,
    }
}

/// Last path component of a project token (`D:/a/b/pi-spai/` → `pi-spai`);
/// a token without separators is returned as is.
pub fn project_leaf(token: &str) -> &str {
    let t = token.trim_end_matches(['/', '\\']);
    t.rsplit(['/', '\\']).next().unwrap_or(t)
}

fn consume(text: &str, range: std::ops::Range<usize>) -> String {
    trim(&replace_with_space(text, range)).to_string()
}

/// `/(?:^|\s)!(high|low|medium)?(?:\s|$)/i` — first match only.
pub fn extract_priority(text: &str) -> (Option<Priority>, String) {
    let found = find_token(text, 0, true, |rest| {
        let after = rest.strip_prefix('!')?;
        let bytes = after.as_bytes();
        for (name, prio) in [
            ("high", Priority::High),
            ("low", Priority::Low),
            ("medium", Priority::Medium),
        ] {
            let n = name.len();
            if bytes.len() >= n
                && bytes[..n].eq_ignore_ascii_case(name.as_bytes())
                && boundary_at(rest, 1 + n)
            {
                return Some((1 + n, prio));
            }
        }
        boundary_at(rest, 1).then_some((1, Priority::High))
    });
    match found {
        Some((range, prio)) => (Some(prio), consume(text, range)),
        None => (None, text.to_string()),
    }
}

fn digits(b: &[u8], at: usize, n: usize) -> bool {
    b.len() >= at + n && b[at..at + n].iter().all(u8::is_ascii_digit)
}

/// Deadline token after `@`: returns (length, normalized `YYYY-MM-DD`).
fn deadline_token(rest: &str, current_year: i32) -> Option<(usize, String)> {
    let b = rest.strip_prefix('@')?.as_bytes();
    // @YYYY-MM-DD
    if digits(b, 0, 4)
        && b.get(4) == Some(&b'-')
        && digits(b, 5, 2)
        && b.get(7) == Some(&b'-')
        && digits(b, 8, 2)
        && boundary_at(rest, 11)
    {
        return Some((11, rest[1..11].to_string()));
    }
    // @D.M. / @DD.MM. / @DD.MM.YYYY (final dot required)
    for dl in [2, 1] {
        if !digits(b, 0, dl) || b.get(dl) != Some(&b'.') {
            continue;
        }
        for ml in [2, 1] {
            let m0 = dl + 1;
            if !digits(b, m0, ml) || b.get(m0 + ml) != Some(&b'.') {
                continue;
            }
            let y0 = m0 + ml + 1;
            for yl in [4, 0] {
                if (yl == 4 && !digits(b, y0, 4)) || !boundary_at(rest, 1 + y0 + yl) {
                    continue;
                }
                let day = &rest[1..1 + dl];
                let month = &rest[1 + m0..1 + m0 + ml];
                let year = if yl == 4 {
                    rest[1 + y0..1 + y0 + 4].to_string()
                } else {
                    current_year.to_string()
                };
                return Some((1 + y0 + yl, format!("{year}-{month:0>2}-{day:0>2}")));
            }
        }
    }
    None
}

/// `@YYYY-MM-DD`, `@DD.MM.`, `@DD.MM.YYYY` → `YYYY-MM-DD`; first match only.
pub fn extract_deadline(text: &str, current_year: i32) -> (Option<String>, String) {
    match find_token(text, 0, true, |rest| deadline_token(rest, current_year)) {
        Some((range, date)) => (Some(date), consume(text, range)),
        None => (None, text.to_string()),
    }
}

fn is_project_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'/' | b':' | b'\\' | b'-')
}

/// Project token after `@`: `"quoted name"` or `[A-Za-z0-9_./:\-]+`.
fn project_token(rest: &str) -> Option<(usize, String)> {
    let after = rest.strip_prefix('@')?;
    if let Some(quoted) = after.strip_prefix('"') {
        let end = quoted.find(['"', '\n'])?;
        if end == 0 || quoted.as_bytes()[end] != b'"' || !boundary_at(rest, 3 + end) {
            return None;
        }
        return Some((3 + end, quoted[..end].to_string()));
    }
    let n = after.bytes().take_while(|&c| is_project_char(c)).count();
    (n > 0 && boundary_at(rest, 1 + n)).then(|| (1 + n, after[..n].to_string()))
}

/// `^\d{4}-\d{2}-\d{2}$` or `^\d{1,2}\.\d{1,2}\.(?:\d{4})?$`.
fn looks_like_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() == 10 && digits(b, 0, 4) && b[4] == b'-' && digits(b, 5, 2) && b[7] == b'-' {
        return digits(b, 8, 2);
    }
    let parts: Vec<&str> = s.split('.').collect();
    let num =
        |p: &str, max: usize| (1..=max).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_digit());
    parts.len() == 3
        && num(parts[0], 2)
        && num(parts[1], 2)
        && (parts[2].is_empty() || (parts[2].len() == 4 && num(parts[2], 4)))
}

/// `@name`, `@"name with spaces"`, `@path`. A date-shaped first match stops the
/// search (it belongs to the deadline extractor), as in pi-spai.
pub fn extract_project(text: &str) -> (Option<String>, String) {
    match find_token(text, 0, true, project_token) {
        Some((_, value)) if looks_like_date(&value) => (None, text.to_string()),
        Some((range, value)) => (Some(value), consume(text, range)),
        None => (None, text.to_string()),
    }
}

fn is_tag_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'/' | b'-')
}

/// Tag block after the leading boundary: `:a:b:` followed by white space or end.
fn tag_block(rest: &str) -> Option<(usize, Vec<String>)> {
    let b = rest.as_bytes();
    if b.first() != Some(&b':') {
        return None;
    }
    let mut pos = 1;
    let mut parts = Vec::new();
    loop {
        let n = b[pos..].iter().take_while(|&&c| is_tag_char(c)).count();
        if n == 0 || b.get(pos + n) != Some(&b':') {
            return None;
        }
        parts.push(rest[pos..pos + n].to_string());
        pos += n + 1;
        if b.get(pos).is_some_and(|&c| is_tag_char(c)) {
            continue;
        }
        return boundary_at(rest, pos).then_some((pos, parts));
    }
}

/// All `:tag:` blocks (`:a:b:` is two tags), de-duplicated, in order. The
/// blocks are replaced by one space, then white space runs collapse.
pub fn extract_tags(text: &str) -> (Vec<String>, String) {
    let mut tags: Vec<String> = Vec::new();
    let mut out = String::new();
    let mut from = 0;
    while let Some((range, parts)) = find_token(text, from, false, tag_block) {
        out.push_str(&text[from..range.start]);
        out.push(' ');
        from = range.end;
        for p in parts {
            if !tags.contains(&p) {
                tags.push(p);
            }
        }
    }
    out.push_str(&text[from..]);
    (tags, trim(&collapse_spaces(&out)).to_string())
}
