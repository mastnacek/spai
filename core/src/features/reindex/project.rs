//! Reindex of one project: plan (pure), then the calls and the writes.

use std::collections::{HashMap, HashSet};
use std::time::UNIX_EPOCH;

use super::files;
use super::{Options, ProjectReport, body, retranslate};
use crate::shared::infra::db::{Db, RecordMeta, StoredText, root_key};
use crate::shared::infra::openrouter::{EMBED_BATCH, Lang, Llm};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, Stored};
use crate::shared::infra::vectors::{text_hash, vector_text};
use crate::shared::kernel::lang::is_english;
use crate::shared::kernel::record::SpaiRecord;

/// One record and what its vector needs.
struct Item<'a> {
    stored: &'a Stored,
    hash: String,
    /// English title, once known.
    title_en: Option<String>,
    embed: bool,
}

impl Item<'_> {
    fn kind(&self) -> &str {
        self.stored.record.kind.as_str()
    }

    /// The text that goes to the embedding model; needs the English title.
    fn text(&self) -> Option<String> {
        let title = self.title_en.as_deref()?;
        Some(vector_text(self.kind(), title, &self.stored.record.tags))
    }
}

/// Old records may be Czech: no `lang: en` and a letter outside ASCII in the title.
fn needs_translation(r: &SpaiRecord) -> bool {
    r.lang.as_deref() != Some("en") && !is_english(&r.title)
}

/// Plans one record against what the database knows: a vector is needed when
/// none exists for this model or it was made from other text; the English
/// title of a Czech record is reused while the title on disk is unchanged.
fn plan<'a>(
    stored: &'a Stored,
    texts: &HashMap<String, StoredText>,
    vectors: &HashMap<String, String>,
) -> Item<'a> {
    let r = &stored.record;
    let hash = text_hash(&vector_text(r.kind.as_str(), &r.title, &r.tags));
    let title_en = if needs_translation(r) {
        texts
            .get(&stored.file_name)
            .filter(|t| t.text_hash == hash)
            .and_then(|t| t.title_en.clone())
    } else {
        Some(r.title.clone())
    };
    let embed = title_en.is_none() || vectors.get(&stored.file_name) != Some(&hash);
    Item {
        stored,
        hash,
        title_en,
        embed,
    }
}

fn mtime(stored: &Stored) -> i64 {
    std::fs::metadata(&stored.path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

pub(super) fn process(
    project: &Project,
    db: Option<&Db>,
    llm: Option<&dyn Llm>,
    model: &str,
    opts: Options,
    now: &str,
) -> ProjectReport {
    let dry_run = opts.dry_run;
    let mut report = ProjectReport {
        name: project.name.clone(),
        path: project.root.display().to_string(),
        ..ProjectReport::default()
    };
    let backlog = Backlog::at(&project.spai_dir);
    let listing = match backlog.list() {
        Ok(l) => l,
        Err(e) => {
            report.errors.push(e.to_string());
            return report;
        }
    };
    report.records = listing.records.len();
    report.unreadable = listing.errors.len();
    let root = root_key(&project.root);
    let known = match db {
        Some(db) => db
            .record_texts(&root)
            .and_then(|t| db.vector_hashes(&root, model).map(|v| (t, v))),
        None => Ok((HashMap::new(), HashMap::new())),
    };
    let (texts, vectors) = match known {
        Ok(k) => k,
        Err(e) => {
            report.errors.push(e);
            return report;
        }
    };
    let bodies = match body::hashes(db, &root) {
        Ok(h) => h,
        Err(e) => {
            report.errors.push(e);
            return report;
        }
    };
    report.to_fix = listing
        .records
        .iter()
        .filter(|s| files::needs(&s.record))
        .count();
    if opts.retranslate {
        report.to_retranslate = retranslate::count(&listing.records);
    }
    body::tally(&mut report, &listing.records, &bodies, opts.retranslate);
    tally(&mut report, &plan_all(&listing.records, &texts, &vectors));
    if dry_run {
        return report;
    }
    let (Some(db), Some(llm)) = (db, llm) else {
        report
            .errors
            .push("no database or OpenRouter API key; nothing was changed".to_string());
        return report;
    };
    if report.to_fix > 0 {
        files::run(&backlog, &listing.records, llm, now, &mut report);
    }
    if opts.retranslate {
        retranslate::titles(&backlog, llm, now, &mut report);
    }
    let listing = match backlog.list() {
        Ok(l) => l,
        Err(e) => {
            report.errors.push(e.to_string());
            return report;
        }
    };
    let mut items = plan_all(&listing.records, &texts, &vectors);
    tally(&mut report, &items);
    match backlog.rebuild_index(now) {
        Ok(r) => {
            report.index_entries = Some(r.entries);
            report.errors.extend(
                r.errors
                    .iter()
                    .map(|(p, m)| format!("{}: {m}", p.display())),
            );
        }
        Err(e) => report.errors.push(e.to_string()),
    }
    translate(&mut items, llm, &mut report);
    store(&items, &listing.errors, db, &root, now, &mut report);
    embed(&items, db, (&root, model), llm, &mut report);
    report.vectors += report.embedded;
    let hashes = db.vector_hashes(&root, model).unwrap_or_default();
    if files::clear_embed(&backlog, &listing.records, &hashes, now, &mut report) > 0 {
        store(&items, &listing.errors, db, &root, now, &mut report);
    }
    body::run(
        &listing.records,
        (db, llm),
        (&root, opts.retranslate),
        &mut report,
    );
    report
}

fn plan_all<'a>(
    records: &'a [Stored],
    texts: &HashMap<String, StoredText>,
    vectors: &HashMap<String, String>,
) -> Vec<Item<'a>> {
    records.iter().map(|s| plan(s, texts, vectors)).collect()
}

/// The planned counts of a project.
fn tally(report: &mut ProjectReport, items: &[Item]) {
    report.to_translate = items.iter().filter(|i| i.title_en.is_none()).count();
    report.to_embed = items.iter().filter(|i| i.embed).count();
    report.embed_calls = report.to_embed.div_ceil(EMBED_BATCH);
    report.vectors = items.iter().filter(|i| !i.embed).count();
}

/// English vector title of the Czech records that have none.
fn translate(items: &mut [Item], llm: &dyn Llm, report: &mut ProjectReport) {
    for item in items.iter_mut().filter(|i| i.title_en.is_none()) {
        match llm.translate(&item.stored.record.title, Lang::En) {
            Ok(title) => {
                item.title_en = Some(title.trim().to_string());
                report.translated += 1;
            }
            Err(e) => report
                .errors
                .push(format!("{}: {e}", item.stored.file_name)),
        }
    }
}

/// Record rows and full text of every readable record; rows of files that are
/// gone from the disk go away. Unreadable files keep their rows.
fn store(
    items: &[Item],
    unreadable: &[(std::path::PathBuf, String)],
    db: &Db,
    root: &str,
    now: &str,
    report: &mut ProjectReport,
) {
    for item in items {
        let meta = RecordMeta {
            project_root: root,
            file: &item.stored.file_name,
            title_en: item.title_en.as_deref(),
            text_hash: &item.hash,
            file_mtime: mtime(item.stored),
            updated_at: now,
        };
        if let Err(e) = db.upsert_record(&meta, &item.stored.record) {
            report
                .errors
                .push(format!("{}: {e}", item.stored.file_name));
        }
    }
    let mut keep: HashSet<String> = items.iter().map(|i| i.stored.file_name.clone()).collect();
    keep.extend(
        unreadable
            .iter()
            .filter_map(|(p, _)| p.file_name())
            .map(|n| n.to_string_lossy().into_owned()),
    );
    if let Err(e) = db.prune(root, &keep) {
        report.errors.push(e);
    }
}

/// Embeds in batches; what is done stays done when a later batch fails.
fn embed(
    items: &[Item],
    db: &Db,
    (root, model): (&str, &str),
    llm: &dyn Llm,
    report: &mut ProjectReport,
) {
    let todo: Vec<(&Item, String)> = items
        .iter()
        .filter(|i| i.embed)
        .filter_map(|i| i.text().map(|t| (i, t)))
        .collect();
    for batch in todo.chunks(EMBED_BATCH) {
        let texts: Vec<&str> = batch.iter().map(|(_, t)| t.as_str()).collect();
        match llm.embed(&texts) {
            Ok(vectors) if vectors.len() == batch.len() => {
                for ((item, _), vector) in batch.iter().zip(vectors) {
                    let file = &item.stored.file_name;
                    match db.upsert_vector(root, file, model, &vector, &item.hash) {
                        Ok(()) => report.embedded += 1,
                        Err(e) => report.errors.push(format!("{file}: {e}")),
                    }
                }
            }
            Ok(_) => report
                .errors
                .push("OpenRouter returned a wrong number of vectors".to_string()),
            Err(e) => {
                report.errors.push(e.to_string());
                break;
            }
        }
    }
}
