use super::*;
use crate::shared::infra::db::{Db, RecordMeta};
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::model::{NoteType, Status};

const LIMITS: Thresholds = Thresholds {
    duplicate: 0.85,
    related: 0.80,
};

#[test]
fn english_line_keeps_metadata_and_asks_only_for_czech() {
    let llm = FakeLlm::default();
    let c = capture(
        ". Fix the index !high @2026-12-24 :bug:\nmore\r\nlines",
        Some(&llm),
        2026,
        true,
    )
    .expect("capture");
    let r = &c.record;
    assert_eq!(
        (r.kind.clone(), r.status.clone()),
        (NoteType::Todo, Status::Todo)
    );
    assert_eq!(r.title, "Fix the index");
    assert_eq!(r.tags, ["bug"]);
    assert_eq!(r.facets.priority.as_deref(), Some("high"));
    assert_eq!(r.facets.deadline.as_deref(), Some("2026-12-24"));
    assert_eq!(r.lang.as_deref(), Some("en"));
    assert_eq!(r.title_cs.as_deref(), Some("cs(Fix the index)"));
    assert_eq!(r.body, "more\nlines");
    assert!(r.pending.is_empty() && c.vector.is_some());
    assert_eq!(*llm.translated.borrow(), ["Fix the index"]);
    assert_eq!(*llm.embedded.borrow(), ["Todo: Fix the index [bug]"]);
    assert_eq!(c.model.as_deref(), Some("fake/embed"));
}

#[test]
fn czech_line_is_translated_and_kept_in_the_body() {
    let llm = FakeLlm::default();
    let c = capture("? Nápad na rejstřík", Some(&llm), 2026, true).expect("capture");
    assert_eq!(c.record.title, "en(Nápad na rejstřík)");
    assert_eq!(c.record.title_cs.as_deref(), Some("Nápad na rejstřík"));
    assert_eq!(c.record.body, "## Původní znění\n\nNápad na rejstřík");
    assert_eq!(*llm.embedded.borrow(), ["Idea: en(Nápad na rejstřík) []"]);
}

#[test]
fn without_a_client_the_missing_parts_are_pending() {
    let en = capture("Fix the index", None, 2026, true).expect("en");
    assert_eq!(en.record.pending, ["translate_cs", "embed"]);
    assert!(en.vector.is_none() && !en.warnings.is_empty());
    let cs = capture("Opravit rejstřík", None, 2026, true).expect("cs");
    assert_eq!(cs.record.pending, ["translate_en", "embed"]);
    assert_eq!(cs.record.title, "Opravit rejstřík");
    assert_eq!(cs.record.lang, None);
    assert!(cs.title_en.is_none() && cs.record.body.is_empty());
    let skipped = capture("Fix the index", None, 2026, false).expect("no cs wanted");
    assert_eq!(skipped.record.pending, ["embed"]);
}

#[test]
fn failed_calls_become_pending_and_warnings() {
    let llm = FakeLlm {
        fail_on: Some("index".to_string()),
        ..FakeLlm::default()
    };
    let c = capture("Fix the index", Some(&llm), 2026, true).expect("capture");
    assert_eq!(c.record.pending, ["translate_cs", "embed"]);
    assert_eq!(c.warnings.len(), 2);
}

#[test]
fn empty_text_and_project_token() {
    assert!(capture("  \n ", None, 2026, true).is_err());
    assert_eq!(
        peek_project("x Fix it @Other :t:", 2026).as_deref(),
        Some("Other")
    );
    assert_eq!(peek_project("Fix it", 2026), None);
    assert_eq!(peek_project("", 2026), None);
}

fn put(db: &Db, root: &str, n: usize, title: &str, vector: &[f32]) {
    let file = format!("f{n}.md");
    let mut r = SpaiRecord::new(&format!("SPAI-{n:03}"), title);
    r.title_cs = Some(format!("cs {title}"));
    let meta = RecordMeta {
        project_root: root,
        file: &file,
        title_en: Some(title),
        text_hash: "h",
        file_mtime: 0,
        updated_at: "2026-11-20 10:00:00",
    };
    db.upsert_record(&meta, &r).expect("record");
    db.upsert_vector(root, &file, "m", vector, "h")
        .expect("vector");
}

fn at(cos: f32) -> Vec<f32> {
    vec![cos, (1.0 - cos * cos).sqrt()]
}

#[test]
fn bands_are_cut_at_the_thresholds_and_sorted() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("i.db")).expect("db");
    put(&db, "D:/x/alpha", 1, "far", &at(0.70));
    put(&db, "D:/x/alpha", 2, "related", &at(0.82));
    put(&db, "D:/x/beta", 3, "near", &at(0.88));
    put(&db, "D:/x/beta", 4, "same", &at(1.0));
    let query = Query {
        title: "q",
        vector: Some((&[1.0, 0.0], "m")),
    };
    let projects = [Project {
        name: "Alpha".to_string(),
        root: "D:/x/alpha".into(),
        spai_dir: "D:/x/alpha/docs/spai".into(),
    }];
    let c = compare(Some(&db), &projects, &query, LIMITS).expect("compare");
    assert_eq!(c.check, Check::Vector);
    let dups: Vec<(&str, &str, f32)> = c
        .duplicates
        .iter()
        .map(|m| (m.project.as_str(), m.id.as_str(), m.score))
        .collect();
    assert_eq!(
        dups,
        [("beta", "SPAI-004", 1.0), ("beta", "SPAI-003", 0.88)]
    );
    assert_eq!(c.duplicates[0].title, "cs same");
    assert_eq!(c.related.len(), 1);
    assert_eq!(
        (c.related[0].project.as_str(), c.related[0].id.as_str()),
        ("Alpha", "SPAI-002")
    );
    assert!(
        c.related[0].path.ends_with("f2.md"),
        "{}",
        c.related[0].path
    );
}

#[test]
fn at_most_five_per_band() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("i.db")).expect("db");
    for n in 1..=8 {
        put(&db, "D:/x/a", n, "dup", &[1.0, 0.0]);
    }
    let query = Query {
        title: "q",
        vector: Some((&[1.0, 0.0], "m")),
    };
    let c = compare(Some(&db), &[], &query, LIMITS).expect("compare");
    assert_eq!((c.duplicates.len(), c.related.len()), (5, 0));
    let other_model = Query {
        title: "q",
        vector: Some((&[1.0, 0.0], "other")),
    };
    assert!(
        compare(Some(&db), &[], &other_model, LIMITS)
            .expect("m")
            .duplicates
            .is_empty()
    );
}

#[test]
fn text_check_matches_the_normalized_title_only() {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("i.db")).expect("db");
    put(&db, "D:/x/a", 1, "Fix the index", &[1.0]);
    let text = |title| Query {
        title,
        vector: None,
    };
    let c = compare(Some(&db), &[], &text("fix, THE index!"), LIMITS).expect("text");
    assert_eq!((c.check, c.duplicates.len()), (Check::Text, 1));
    assert!(
        compare(Some(&db), &[], &text("fix the cache"), LIMITS)
            .expect("no")
            .duplicates
            .is_empty()
    );
    assert!(
        compare(None, &[], &text("fix the index"), LIMITS)
            .expect("no db")
            .duplicates
            .is_empty()
    );
    assert!(
        compare(Some(&db), &[], &text("!!"), LIMITS)
            .expect("empty")
            .duplicates
            .is_empty()
    );
}
