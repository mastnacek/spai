//! The files phase of a reindex: `pending` tokens that only change the record
//! file (`translate_en`, `retitle_en`, `translate_cs`, `embed`) and the missing
//! `title_cs` of English records. Translations are fetched before the lock;
//! the write happens under the lock only if the file is still as it was read.
//! A failed translation leaves the file and its tokens as they are.

use std::collections::HashMap;

use super::ProjectReport;
use crate::shared::capture::{ORIGINAL_HEADING, with_original};
use crate::shared::infra::openrouter::{Lang, Llm};
use crate::shared::infra::store::{Backlog, Stored};
use crate::shared::infra::vectors::{text_hash, vector_text};
use crate::shared::kernel::lang::is_english;
use crate::shared::kernel::record::{SpaiRecord, retitle_line, spai_line};

const TRANSLATE_EN: &str = "translate_en";
const RETITLE_EN: &str = "retitle_en";
const TRANSLATE_CS: &str = "translate_cs";
const EMBED: &str = "embed";

fn has(r: &SpaiRecord, token: &str) -> bool {
    r.pending.iter().any(|t| t == token)
}

fn drop_token(r: &mut SpaiRecord, token: &str) {
    r.pending.retain(|t| t != token);
}

/// English by its own mark or by its title (old pi-spai records have no `lang`).
pub(super) fn english_like(r: &SpaiRecord) -> bool {
    r.lang.as_deref() == Some("en") || is_english(&r.title)
}

/// True when the file has work for this phase.
pub(super) fn needs(r: &SpaiRecord) -> bool {
    has(r, TRANSLATE_EN)
        || has(r, RETITLE_EN)
        || has(r, TRANSLATE_CS)
        || (r.title_cs.is_none() && english_like(r))
}

/// What one record got.
#[derive(Default)]
struct Done {
    translated: bool,
    retitled: bool,
    title_cs: bool,
}

fn translate(llm: &dyn Llm, text: &str, to: Lang) -> Result<String, String> {
    let t = llm.translate(text, to).map_err(|e| e.to_string())?;
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("empty translation to {}", to.name()));
    }
    Ok(t.to_string())
}

/// The record with its tokens resolved, or the reason it cannot be.
fn resolve(r: &SpaiRecord, llm: &dyn Llm) -> Result<(SpaiRecord, Done), String> {
    let mut n = r.clone();
    let mut done = Done::default();
    if has(&n, TRANSLATE_EN) {
        if !is_english(&n.title) {
            let line = spai_line(&n);
            let en = translate(llm, &n.title, Lang::En)?;
            let old = std::mem::replace(&mut n.title, en.clone());
            n.body = retitle_line(&n.body, &old, &en);
            if !n.body.contains(ORIGINAL_HEADING) {
                n.body = with_original(&n.body, &line);
            }
            n.title_cs.get_or_insert(old);
            done.translated = true;
        }
        n.lang = Some("en".to_string());
        drop_token(&mut n, TRANSLATE_EN);
    }
    if has(&n, RETITLE_EN) {
        if let Some(cs) = n.title_cs.clone() {
            let en = translate(llm, &cs, Lang::En)?;
            let old = std::mem::replace(&mut n.title, en.clone());
            n.body = retitle_line(&n.body, &old, &en);
            done.retitled = true;
        }
        drop_token(&mut n, RETITLE_EN);
    }
    if n.title_cs.is_none() && english_like(&n) {
        n.title_cs = Some(translate(llm, &n.title, Lang::Cs)?);
        done.title_cs = true;
    }
    if n.title_cs.is_some() {
        drop_token(&mut n, TRANSLATE_CS);
    }
    Ok((n, done))
}

/// Resolves the tokens of every record that has work; the counts and the
/// errors go into `report`.
pub(super) fn run(
    backlog: &Backlog,
    records: &[Stored],
    llm: &dyn Llm,
    now: &str,
    report: &mut ProjectReport,
) {
    for stored in records.iter().filter(|s| needs(&s.record)) {
        let (new, done) = match resolve(&stored.record, llm) {
            Ok(r) => r,
            Err(e) => {
                report.errors.push(format!("{}: {e}", stored.file_name));
                continue;
            }
        };
        if new == stored.record {
            continue;
        }
        let path = stored.path.to_string_lossy();
        let written = backlog.update(&path, now, |rec| {
            if *rec != stored.record {
                return Err("the file changed meanwhile; next run".to_string());
            }
            *rec = new;
            Ok(())
        });
        match written {
            Ok(_) => {
                report.files_translated += usize::from(done.translated);
                report.files_retitled += usize::from(done.retitled);
                report.titles_cs += usize::from(done.title_cs);
            }
            Err(e) => report.errors.push(format!("{}: {e}", stored.file_name)),
        }
    }
}

/// Removes `embed` from the records whose vector is in the database now.
/// `vectors`: file name → hash of the stored vector. Returns how many files changed.
pub(super) fn clear_embed(
    backlog: &Backlog,
    records: &[Stored],
    vectors: &HashMap<String, String>,
    now: &str,
    report: &mut ProjectReport,
) -> usize {
    let mut cleared = 0;
    for stored in records.iter().filter(|s| has(&s.record, EMBED)) {
        let r = &stored.record;
        let hash = text_hash(&vector_text(r.kind.as_str(), &r.title, &r.tags));
        if vectors.get(&stored.file_name) != Some(&hash) || has(r, TRANSLATE_EN) {
            continue;
        }
        let path = stored.path.to_string_lossy();
        let written = backlog.update(&path, now, |rec| {
            if *rec != stored.record {
                return Err("the file changed meanwhile; next run".to_string());
            }
            drop_token(rec, EMBED);
            Ok(())
        });
        match written {
            Ok(_) => cleared += 1,
            Err(e) => report.errors.push(format!("{}: {e}", stored.file_name)),
        }
    }
    cleared
}
