use std::fs;

use super::*;
use crate::shared::infra::db::{RecordMeta, root_key};
use crate::shared::infra::openrouter::fake::{FakeLlm, vector_of};
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::record::SpaiRecord;

struct Fx {
    t: TestDir,
    db: Db,
    projects: Vec<Project>,
}

/// A database that knows one record of project "other".
fn fx() -> Fx {
    let t = TestDir::new();
    let root = t.path().join("other");
    let db = Db::open(&t.path().join("central/index.db")).expect("db");
    let key = root_key(&root);
    let mut r = SpaiRecord::new("SPAI-007", "Fix the index");
    r.title_cs = Some("Oprav rejstřík".to_string());
    let meta = RecordMeta {
        project_root: &key,
        file: "x.md",
        title_en: Some("Fix the index"),
        text_hash: "h",
        file_mtime: 0,
        updated_at: "2026-11-20 10:00:00",
    };
    db.upsert_record(&meta, &r).expect("record");
    db.upsert_vector(
        &key,
        "x.md",
        "fake/embed",
        &vector_of("Note: Fix the index []"),
        "h",
    )
    .expect("vector");
    let projects = vec![Project {
        name: "other".to_string(),
        spai_dir: root.join("docs/spai"),
        root,
    }];
    Fx { t, db, projects }
}

fn ctx<'a>(fx: &'a Fx, llm: Option<&'a dyn Llm>) -> Ctx<'a> {
    Ctx {
        projects: &fx.projects,
        llm,
        db: Some(&fx.db),
        limits: Thresholds::from_percent(85, 80),
        year: 2026,
    }
}

#[test]
fn finds_the_duplicate_and_writes_nothing() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = run(&ctx(&fx, Some(&llm)), "Fix the index").expect("similar");
    assert_eq!(r.check, Check::Vector);
    assert_eq!(r.duplicates.len(), 1);
    let d = &r.duplicates[0];
    assert_eq!(
        (d.project.as_str(), d.id.as_str(), d.score),
        ("other", "SPAI-007", 1.0)
    );
    assert_eq!(d.title, "Oprav rejstřík");
    assert_eq!(r.title, "Fix the index");
    assert_eq!(
        *llm.translated.borrow(),
        Vec::<String>::new(),
        "no Czech title is needed"
    );
    let root = root_key(&fx.projects[0].root);
    assert_eq!(fx.db.record_count(&root).expect("count"), 1);
    assert!(!fx.projects[0].root.exists(), "no backlog was created");
    let files: Vec<_> = fs::read_dir(fx.t.path()).expect("dir").flatten().collect();
    assert_eq!(files.len(), 1, "only the database folder");
}

#[test]
fn czech_text_is_translated_before_the_comparison() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = run(&ctx(&fx, Some(&llm)), "Nic podobného ěščř").expect("similar");
    assert_eq!(r.title, "en(Nic podobného ěščř)");
    assert_eq!(r.title_cs.as_deref(), Some("Nic podobného ěščř"));
    assert!(r.duplicates.is_empty());
}

#[test]
fn without_a_client_only_the_title_is_compared() {
    let fx = fx();
    let r = run(&ctx(&fx, None), "FIX the index.").expect("similar");
    assert_eq!(r.check, Check::Text);
    assert_eq!(r.duplicates.len(), 1);
    assert!(!r.warnings.is_empty());
    let none = Ctx {
        db: None,
        ..ctx(&fx, None)
    };
    let r = run(&none, "Fix the index").expect("no db");
    assert!(r.duplicates.is_empty() && r.related.is_empty());
    assert!(run(&none, "").is_err());
}
