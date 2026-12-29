//! The Czech body of a record, for display only. The English body stays in the
//! file; its translation is a derived cache in the database, keyed by record
//! and by the hash of the text that was translated: the body without the SPAI
//! line (the title has its own Czech form) and without the `## Log` and
//! `## Původní znění` sections. A log entry or a status change therefore never
//! makes the copy stale; an edit of the text does.

#[cfg(test)]
mod tests;

use crate::shared::infra::db::Db;
use crate::shared::infra::openrouter::{Lang, Llm};
use crate::shared::infra::store::Stored;
use crate::shared::infra::vectors::text_hash;
use crate::shared::kernel::chunks::{Parts, Unit, partition, split, text_units};
use crate::shared::kernel::record::retitle_line;

/// Translations a body needs, and the hash of the text they are made from;
/// `None` when the body has no text to translate.
pub struct Plan {
    pub hash: String,
    pub calls: usize,
}

pub fn plan(body: &str) -> Option<Plan> {
    let parts = partition(body);
    let calls = text_units(&split(&parts.text));
    (calls > 0).then(|| Plan {
        hash: text_hash(&parts.text),
        calls,
    })
}

/// The Czech text, and the units that stayed English because the model's
/// answer changed a name or command it had to keep.
fn translate_units(llm: &dyn Llm, units: &[Unit]) -> Result<(String, Vec<String>), String> {
    let mut lines = Vec::with_capacity(units.len());
    let mut english = Vec::new();
    for unit in units {
        match unit {
            Unit::Keep(line) => lines.push(line.clone()),
            Unit::Text { prefix, text } => {
                let t = match llm.translate(text, Lang::Cs) {
                    Ok(t) => t,
                    Err(e) if e.is_rejection() => {
                        english.push(text.lines().next().unwrap_or_default().to_string());
                        lines.push(format!("{prefix}{text}"));
                        continue;
                    }
                    Err(e) => return Err(e.to_string()),
                };
                let t = t.trim();
                if t.is_empty() {
                    return Err("empty translation to Czech".to_string());
                }
                lines.push(format!("{prefix}{t}"));
            }
        }
    }
    Ok((lines.join("\n"), english))
}

/// What a refresh did.
#[derive(Debug, PartialEq, Eq)]
pub struct Refreshed {
    /// Translations made.
    pub calls: usize,
    /// First lines of the units that stayed English.
    pub english: Vec<String>,
}

/// Translates the body of `stored` and stores it, unless the stored copy is of
/// the same text (or `force`). Returns the translations made; the database is
/// not touched when one fails.
pub fn refresh(
    db: &Db,
    llm: &dyn Llm,
    root: &str,
    stored: &Stored,
    force: bool,
) -> Result<usize, String> {
    refresh_report(db, llm, root, stored, force).map(|r| r.calls)
}

/// Like [`refresh`]; a unit whose translation was rejected stays English
/// (the rest is translated) and is named in the result.
pub fn refresh_report(
    db: &Db,
    llm: &dyn Llm,
    root: &str,
    stored: &Stored,
    force: bool,
) -> Result<Refreshed, String> {
    let none = Refreshed {
        calls: 0,
        english: Vec::new(),
    };
    let Some(plan) = plan(&stored.record.body) else {
        return Ok(none);
    };
    let known = db.body_cs(root, &stored.file_name)?;
    if !force && known.is_some_and(|k| k.body_hash == plan.hash) {
        return Ok(none);
    }
    let parts = partition(&stored.record.body);
    let (czech, english) = translate_units(llm, &split(&parts.text))?;
    db.upsert_body_cs(root, &stored.file_name, &plan.hash, &czech)?;
    Ok(Refreshed {
        calls: plan.calls,
        english,
    })
}

/// The Czech body as the database has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Czech {
    /// SPAI line with the Czech title, translated text, verbatim sections as they are now.
    pub text: String,
    /// The English text changed after this was made.
    pub stale: bool,
}

fn compose(parts: &Parts, czech: &str, stored: &Stored) -> String {
    let r = &stored.record;
    let first = parts.first.as_deref().map(|line| match &r.title_cs {
        Some(cs) => retitle_line(line, &r.title, cs),
        None => line.to_string(),
    });
    [
        first.unwrap_or_default(),
        czech.to_string(),
        parts.tail.clone(),
    ]
    .into_iter()
    .filter(|p| !p.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n")
}

/// The Czech body of `stored`; `None` when it has no text or no copy yet.
pub fn lookup(db: &Db, root: &str, stored: &Stored) -> Result<Option<Czech>, String> {
    let parts = partition(&stored.record.body);
    if text_units(&split(&parts.text)) == 0 {
        return Ok(None);
    }
    let Some(row) = db.body_cs(root, &stored.file_name)? else {
        return Ok(None);
    };
    Ok(Some(Czech {
        text: compose(&parts, &row.text, stored),
        stale: row.body_hash != text_hash(&parts.text),
    }))
}
