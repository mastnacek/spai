//! A new record as `add` and `similar` see it: the SPAI line becomes type,
//! status, tags, an English title (translated when the input is not English),
//! a Czech title for display and the vector of the English text. Calls to
//! OpenRouter are optional: what is missing is listed in `pending`.

mod compare;
#[cfg(test)]
mod tests;

pub use compare::{Check, Comparison, Match, Query, Thresholds, compare};

use crate::shared::infra::openrouter::{Lang, Llm};
use crate::shared::infra::vectors::{text_hash, vector_text};
use crate::shared::kernel::lang::is_english;
use crate::shared::kernel::record::SpaiRecord;
use crate::shared::kernel::syntax::{parse_inline_meta, parse_spai};

/// Heading of the section that keeps the original (non-English) text.
pub const ORIGINAL_HEADING: &str = "## Původní znění";

/// The record to write (no id, no timestamp, no source yet) and its vector.
#[derive(Debug, Clone)]
pub struct Capture {
    pub record: SpaiRecord,
    /// English title; `None` while a non-English input is not translated.
    pub title_en: Option<String>,
    pub vector: Option<Vec<f32>>,
    /// Embedding model of `vector`.
    pub model: Option<String>,
    /// Hash of the vector text of the record as the file will hold it.
    pub hash: String,
    /// Messages for stderr.
    pub warnings: Vec<String>,
}

/// The `@project` token of the first line, if any.
pub fn peek_project(text: &str, year: i32) -> Option<String> {
    let text = text.replace("\r\n", "\n");
    let first = parse_spai(&text, None, year).first_line_index?;
    let line = text.split('\n').nth(first)?;
    parse_inline_meta(line, year).project
}

/// Translations and the embedding for one text; failures become warnings.
struct Calls<'a> {
    llm: Option<&'a dyn Llm>,
    warnings: Vec<String>,
}

impl Calls<'_> {
    fn translate(&mut self, text: &str, to: Lang) -> Option<String> {
        let llm = self.llm?;
        match llm.translate(text, to) {
            Ok(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
            Ok(_) => {
                self.warnings
                    .push(format!("empty translation to {}", to.name()));
                None
            }
            Err(e) => {
                self.warnings
                    .push(format!("translation to {} failed: {e}", to.name()));
                None
            }
        }
    }

    fn embed(&mut self, text: &str) -> Option<(Vec<f32>, String)> {
        let llm = self.llm?;
        match llm.embed(&[text]) {
            Ok(mut v) if v.len() == 1 => v.pop().map(|v| (v, llm.embedding_model().to_string())),
            Ok(_) => {
                self.warnings
                    .push("OpenRouter returned a wrong number of vectors".to_string());
                None
            }
            Err(e) => {
                self.warnings.push(format!("embedding failed: {e}"));
                None
            }
        }
    }
}

/// `body` with the original text added under [`ORIGINAL_HEADING`].
pub fn with_original(body: &str, original: &str) -> String {
    let section = format!("{ORIGINAL_HEADING}\n\n{original}");
    if body.is_empty() {
        section
    } else {
        format!("{body}\n\n{section}")
    }
}

/// Builds the record of `text` (a SPAI line, more lines are the body).
/// `want_cs` asks for the Czech title (`similar` does not need it).
pub fn capture(
    text: &str,
    llm: Option<&dyn Llm>,
    year: i32,
    want_cs: bool,
) -> Result<Capture, String> {
    let text = text.replace("\r\n", "\n");
    let parsed = parse_spai(&text, None, year);
    let Some(first) = parsed.first_line_index else {
        return Err("nothing to record: the text is empty".to_string());
    };
    let lines: Vec<&str> = text.split('\n').collect();
    let meta = parse_inline_meta(lines[first], year);
    let mut body = lines[first + 1..].join("\n").trim().to_string();

    let original = parsed.title.clone();
    let mut rec = SpaiRecord::new("", &original);
    rec.kind = parsed.note_type;
    rec.status = parsed.status;
    rec.symbol = parsed.symbol;
    rec.tags = meta.tags;
    rec.facets.priority = meta.priority.map(|p| p.as_str().to_string());
    rec.facets.deadline = meta.deadline;

    let mut calls = Calls {
        llm,
        warnings: Vec::new(),
    };
    if llm.is_none() {
        calls.warnings.push(
            "no OpenRouter API key: nothing translated or embedded, duplicates checked by title only"
                .to_string(),
        );
    }
    let mut pending = Vec::new();
    let title_en = if is_english(&original) {
        rec.lang = Some("en".to_string());
        if want_cs {
            rec.title_cs = calls.translate(&original, Lang::Cs);
            if rec.title_cs.is_none() {
                pending.push("translate_cs".to_string());
            }
        }
        Some(original)
    } else {
        rec.title_cs = Some(original.clone());
        match calls.translate(&original, Lang::En) {
            Some(en) => {
                rec.title = en.clone();
                rec.lang = Some("en".to_string());
                body = with_original(&body, &original);
                Some(en)
            }
            None => {
                pending.push("translate_en".to_string());
                None
            }
        }
    };
    let hash = text_hash(&vector_text(rec.kind.as_str(), &rec.title, &rec.tags));
    let embedded = title_en
        .as_deref()
        .map(|en| vector_text(rec.kind.as_str(), en, &rec.tags))
        .and_then(|t| calls.embed(&t));
    if embedded.is_none() {
        pending.push("embed".to_string());
    }
    let (vector, model) = match embedded {
        Some((v, m)) => (Some(v), Some(m)),
        None => (None, None),
    };
    rec.pending = pending;
    rec.body = body;
    Ok(Capture {
        record: rec,
        title_en,
        vector,
        model,
        hash,
        warnings: calls.warnings,
    })
}
