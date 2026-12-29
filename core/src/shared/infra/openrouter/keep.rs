//! Names and commands that must reach the translator untouched. They are
//! wrapped in `<keep>…</keep>` like cc-prompt-translate does: backtick spans,
//! `spai <command>` phrases, flags, paths and file names, URLs, `SPAI-NNN` ids
//! and a list of product and program names. The tags come off after the
//! translation, and a reply that lost or changed a wrapped term is rejected.

pub(super) const OPEN: &str = "<keep>";
pub(super) const CLOSE: &str = "</keep>";

/// Every command of the CLI; `spai check` is a name, not two words.
pub const COMMAND_NAMES: [&str; 18] = [
    "add",
    "similar",
    "list",
    "show",
    "set",
    "log",
    "delete",
    "renumber",
    "dep",
    "ready",
    "check",
    "search",
    "status",
    "where",
    "projects",
    "reindex",
    "calibrate",
    "help",
];

/// Names that are never translated (compared without regard to case).
const NAMES: [&str; 13] = [
    "spai",
    "herdr",
    "pi",
    "pi-spai",
    "herdr-spai",
    "uma",
    "openrouter",
    "sidebar",
    "kanban",
    "sqlite",
    "fts5",
    "git",
    "worktree",
];

/// Names of two words.
const PHRASES: [(&str, &str); 2] = [("claude", "code"), ("code", "mode")];

const EXTENSIONS: [&str; 18] = [
    "md", "json", "rs", "toml", "db", "ts", "js", "py", "sh", "txt", "yml", "yaml", "lock", "exe",
    "html", "css", "log", "csv",
];

/// First folders of paths written as `dir/name`.
const DIRS: [&str; 12] = [
    "docs", "core", "cli", "src", "scripts", "target", "tests", "plugins", "hooks", "prompts",
    "features", "shared",
];

fn is_flag(w: &str) -> bool {
    w.strip_prefix("--")
        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphanumeric()))
}

fn is_url(w: &str) -> bool {
    ["http://", "https://", "ftp://", "file://"]
        .iter()
        .any(|s| w.starts_with(s))
}

fn is_spai_id(w: &str) -> bool {
    w.strip_prefix("SPAI-")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

fn path_char(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(
            c,
            '/' | '\\' | '.' | '_' | '-' | '~' | ':' | '@' | '*' | '$' | '%'
        )
}

/// `a/b` of plain words (`and/or`) is prose unless it starts with a known folder.
fn is_path(w: &str) -> bool {
    let slashes = w.matches(['/', '\\']).count();
    if slashes == 0 || !w.chars().all(path_char) || !w.chars().any(char::is_alphanumeric) {
        return false;
    }
    let plain = w.chars().all(|c| c.is_alphabetic() || c == '/');
    let known = w.split('/').next().is_some_and(|d| DIRS.contains(&d));
    !(slashes == 1 && plain && !known)
}

fn is_file(w: &str) -> bool {
    let ok = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-');
    w.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty()
            && w.chars().all(ok)
            && EXTENSIONS.iter().any(|e| ext.eq_ignore_ascii_case(e))
    })
}

fn is_term(w: &str) -> bool {
    NAMES.iter().any(|n| w.eq_ignore_ascii_case(n))
        || is_flag(w)
        || is_url(w)
        || is_spai_id(w)
        || is_path(w)
        || is_file(w)
}

/// End of the text a code span may reach: up to the first blank line.
fn span_limit(text: &str) -> usize {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if at > 0 && line.trim().is_empty() {
            return at;
        }
        at += line.len();
    }
    text.len()
}

/// Length of the run of backticks at the start of `text`.
fn run_len(text: &str) -> usize {
    text.bytes().take_while(|b| *b == b'`').count()
}

/// Where a span opened by a run of `n` backticks closes: the next run of
/// exactly `n`, before a blank line. `rest` follows the opening run.
fn close_at(rest: &str, n: usize) -> Option<usize> {
    let rest = &rest[..span_limit(rest)];
    let mut i = 0;
    while let Some(p) = rest[i..].find('`') {
        let len = run_len(&rest[i + p..]);
        if len == n {
            return Some(i + p);
        }
        i += p + len;
    }
    None
}

/// Text cut into backtick spans (true) and the rest. Spans pair like
/// markdown does: a run of n backticks closes with the next run of n, and a
/// span may hold a line break but not a blank line. An unpaired run is text.
fn spans(text: &str) -> Vec<(bool, &str)> {
    let mut parts = Vec::new();
    let (mut plain, mut at) = (0, 0);
    while let Some(p) = text[at..].find('`') {
        let start = at + p;
        let n = run_len(&text[start..]);
        let body = start + n;
        match close_at(&text[body..], n) {
            Some(q) => {
                if start > plain {
                    parts.push((false, &text[plain..start]));
                }
                at = body + q + n;
                parts.push((true, &text[start..at]));
                plain = at;
            }
            None => at = body,
        }
    }
    if plain < text.len() {
        parts.push((false, &text[plain..]));
    }
    parts
}

/// Words and the white space between them.
fn pieces(text: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut space = text.starts_with(char::is_whitespace);
    for (i, c) in text.char_indices() {
        if c.is_whitespace() != space {
            out.push((space, &text[start..i]));
            start = i;
            space = !space;
        }
    }
    if start < text.len() {
        out.push((space, &text[start..]));
    }
    out
}

/// Opening quotes and brackets, the word, closing punctuation.
fn trim_word(w: &str) -> (&str, &str, &str) {
    let s = w.trim_start_matches(['(', '"', '\'', '[']);
    let core = s.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'', ']']);
    (&w[..w.len() - s.len()], core, &s[core.len()..])
}

/// The second word of a phrase that starts at piece `i`: needs a space on one line between.
fn next_word<'a>(p: &[(bool, &'a str)], i: usize) -> Option<(&'a str, &'a str)> {
    let (gap, word) = (p.get(i + 1)?, p.get(i + 2)?);
    let (lead, core, _) = trim_word(word.1);
    (gap.0 && !gap.1.contains('\n') && !word.0 && lead.is_empty() && !core.is_empty())
        .then_some((gap.1, word.1))
}

fn is_phrase(first: &str, second: &str) -> bool {
    let (_, second, _) = trim_word(second);
    (first.eq_ignore_ascii_case("spai")
        && COMMAND_NAMES.iter().any(|c| second.eq_ignore_ascii_case(c)))
        || PHRASES
            .iter()
            .any(|(a, b)| first.eq_ignore_ascii_case(a) && second.eq_ignore_ascii_case(b))
}

fn wrap_words(text: &str, out: &mut String, terms: &mut Vec<String>) {
    let p = pieces(text);
    let mut i = 0;
    while i < p.len() {
        let (space, word) = p[i];
        let (lead, core, trail) = trim_word(word);
        if space || core.is_empty() {
            out.push_str(word);
            i += 1;
            continue;
        }
        if trail.is_empty()
            && let Some((gap, second)) = next_word(&p, i)
            && is_phrase(core, second)
        {
            let (_, core2, trail2) = trim_word(second);
            let term = format!("{core}{gap}{core2}");
            out.push_str(&format!("{lead}{OPEN}{term}{CLOSE}{trail2}"));
            terms.push(term);
            i += 3;
        } else if is_term(core) {
            out.push_str(&format!("{lead}{OPEN}{core}{CLOSE}{trail}"));
            terms.push(core.to_string());
            i += 1;
        } else {
            out.push_str(word);
            i += 1;
        }
    }
}

/// `text` with the terms wrapped, and the terms in order.
pub(super) fn wrap(text: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut terms = Vec::new();
    for (span, part) in spans(text) {
        if span {
            out.push_str(&format!("{OPEN}{part}{CLOSE}"));
            terms.push(part.to_string());
        } else {
            wrap_words(part, &mut out, &mut terms);
        }
    }
    (out, terms)
}
