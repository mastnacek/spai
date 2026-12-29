//! What must survive translation: SPAI tokens and whole code blocks and tables
//! are swapped for placeholders before the model sees the text and put back
//! afterwards; names, commands, paths and the like are wrapped in `<keep>`
//! tags (see `keep`). A placeholder or a kept term the model dropped or
//! changed is an error, never a silently changed record.

use super::REJECTED;
use super::keep::{CLOSE, OPEN, wrap};
use crate::shared::kernel::syntax::match_prefix;

/// Text with its SPAI tokens replaced by `__SPAI_KEEP_n__`.
pub(super) struct Protected {
    /// Line prefix (`. `, `? `, …), put back in front of the result.
    prefix: String,
    /// Text to translate.
    pub(super) text: String,
    tokens: Vec<String>,
    /// Terms wrapped in `<keep>`, in order (placeholders inside them not resolved).
    keeps: Vec<String>,
}

fn is_tag(word: &str) -> bool {
    let inner = word.strip_prefix(':').and_then(|w| w.strip_suffix(':'));
    inner.is_some_and(|i| {
        !i.is_empty()
            && i.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':'))
    })
}

fn is_token(word: &str) -> bool {
    let marked = (word.starts_with('@') || word.starts_with('!')) && word.chars().count() > 1;
    marked || is_tag(word)
}

fn placeholder(n: usize) -> String {
    format!("__SPAI_KEEP_{n}__")
}

/// A markdown table: pipe rows, the second one a separator.
fn is_table(rows: &[&str]) -> bool {
    rows.len() >= 2
        && rows[1]
            .chars()
            .all(|c| matches!(c, '|' | ':' | '-' | ' ' | '\t'))
}

fn is_row(line: &str) -> bool {
    let t = line.trim();
    t.len() > 1 && t.starts_with('|') && t.ends_with('|')
}

/// Code blocks and tables become one placeholder each.
fn mask_blocks(text: &str, tokens: &mut Vec<String>) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    let mut hide = |block: &[&str], out: &mut Vec<String>| {
        out.push(placeholder(tokens.len()));
        tokens.push(block.join("\n"));
    };
    while i < lines.len() {
        if lines[i].trim_start().starts_with("```") {
            let end = lines[i + 1..]
                .iter()
                .position(|l| l.trim_start().starts_with("```"))
                .map_or(lines.len(), |p| i + 2 + p);
            hide(&lines[i..end], &mut out);
            i = end;
            continue;
        }
        let run = lines[i..].iter().take_while(|l| is_row(l)).count();
        if run > 0 && is_table(&lines[i..i + run]) {
            hide(&lines[i..i + run], &mut out);
            i += run;
            continue;
        }
        out.push(lines[i].to_string());
        i += 1;
    }
    out.join("\n")
}

pub(super) fn protect(input: &str) -> Protected {
    let (prefix, rest) = match match_prefix(input) {
        Some(def) => (def.prefix.to_string(), &input[def.prefix.len()..]),
        None => (String::new(), input),
    };
    let mut tokens = Vec::new();
    let rest = mask_blocks(rest, &mut tokens);
    let mut out = String::new();
    let mut word = String::new();
    let mut flush = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        // Closing punctuation stays outside the token: `@api,` keeps its comma.
        let core = word.trim_end_matches(['.', ',', ';', '?', ')']);
        if is_token(core) {
            out.push_str(&placeholder(tokens.len()));
            out.push_str(&word[core.len()..]);
            tokens.push(core.to_string());
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in rest.chars() {
        if c.is_whitespace() {
            flush(&mut word, &mut out);
            out.push(c);
        } else {
            word.push(c);
        }
    }
    flush(&mut word, &mut out);
    let (text, keeps) = wrap(&out);
    Protected {
        prefix,
        text,
        tokens,
        keeps,
    }
}

impl Protected {
    /// `text` with every placeholder replaced by what it stands for.
    fn resolve(&self, text: &str) -> String {
        let mut text = text.to_string();
        for (n, token) in self.tokens.iter().enumerate() {
            text = text.replace(&placeholder(n), token);
        }
        text
    }

    /// Puts tokens and prefix back; `Err` names the placeholder or term that was lost.
    pub(super) fn restore(&self, translated: &str) -> Result<String, String> {
        let mut text = translated.trim().to_string();
        for (n, token) in self.tokens.iter().enumerate() {
            let mark = placeholder(n);
            if text.matches(&mark).count() != 1 {
                return Err(format!(
                    "translation changed a protected token ({token}); {REJECTED}"
                ));
            }
            text = text.replace(&mark, token);
        }
        if text.contains("__SPAI_KEEP_") {
            return Err(format!(
                "translation invented a protected token; {REJECTED}"
            ));
        }
        let terms: Vec<String> = self.keeps.iter().map(|k| self.resolve(k)).collect();
        for term in &terms {
            let need = terms.iter().filter(|t| *t == term).count();
            if text.matches(&format!("{OPEN}{term}{CLOSE}")).count() < need {
                return Err(format!(
                    "translation changed a kept term ({term}); {REJECTED}"
                ));
            }
        }
        let text = text.replace(OPEN, "").replace(CLOSE, "");
        Ok(format!("{}{text}", self.prefix))
    }
}
