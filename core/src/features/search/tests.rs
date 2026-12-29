use super::*;
use crate::shared::infra::db::RecordMeta;
use crate::shared::infra::openrouter::fake::{FakeLlm, vector_of};
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::model::Status;
use crate::shared::kernel::record::SpaiRecord;

const MODEL: &str = "fake/embed";

struct Fx {
    t: TestDir,
    db: Db,
}

fn fx() -> Fx {
    let t = TestDir::new();
    let db = Db::open(&t.path().join("central/index.db")).expect("db");
    Fx { t, db }
}

impl Fx {
    fn root(&self, project: &str) -> String {
        root_key(&self.t.path().join(project))
    }

    /// A record in the database; `vector` is the text it was embedded from.
    fn put(
        &self,
        project: &str,
        id: &str,
        title: &str,
        cs: Option<&str>,
        body: &str,
        vector: Option<&str>,
    ) {
        let root = self.root(project);
        let file = format!("2026-11-20-{id}-x.md");
        let mut r = SpaiRecord::new(id, title);
        r.status = Status::Todo;
        r.title_cs = cs.map(str::to_string);
        r.body = body.to_string();
        let meta = RecordMeta {
            project_root: &root,
            file: &file,
            title_en: Some(title),
            text_hash: "h",
            file_mtime: 0,
            updated_at: "2026-11-20 10:00:00",
        };
        self.db.upsert_record(&meta, &r).expect("record");
        if let Some(text) = vector {
            self.db
                .upsert_vector(&root, &file, MODEL, &vector_of(text), "h")
                .expect("vector");
        }
    }

    fn search(&self, llm: Option<&dyn Llm>, only: Option<&str>, limit: usize, q: &str) -> Report {
        let ctx = Ctx {
            projects: &[],
            llm,
            db: Some(&self.db),
            only: only.map(|p| self.root(p)),
            limit,
        };
        run(&ctx, q).expect("search")
    }
}

fn ids(r: &Report) -> Vec<&str> {
    r.results.iter().map(|h| h.id.as_str()).collect()
}

#[test]
fn vector_and_words_are_merged_and_the_source_is_named() {
    let fx = fx();
    fx.put(
        "alpha",
        "SPAI-001",
        "Fix the index",
        None,
        "",
        Some("fix the index"),
    );
    fx.put(
        "alpha",
        "SPAI-002",
        "Index of the slow start",
        None,
        "",
        Some("slow index start"),
    );
    fx.put("beta", "SPAI-003", "Fix the index now", None, "", None);
    fx.put(
        "beta",
        "SPAI-004",
        "Deploy the server",
        None,
        "",
        Some("deploy server"),
    );
    let llm = FakeLlm::default();
    let r = fx.search(Some(&llm), None, 10, "fix the index");
    assert_eq!(r.check, Check::Vector);
    assert_eq!(r.results[0].id, "SPAI-001");
    let source = |id: &str| r.results.iter().find(|h| h.id == id).map(|h| h.source);
    assert_eq!(source("SPAI-001"), Some(Source::Both));
    assert_eq!(
        source("SPAI-003"),
        Some(Source::Text),
        "no vector, found by words"
    );
    assert_eq!(
        source("SPAI-002"),
        Some(Source::Vector),
        "words do not all match"
    );
    assert!(r.results[0].similarity.is_some_and(|s| s > 0.99));
    assert!(
        r.results.iter().any(|h| h.project == "beta"),
        "all projects by default"
    );
    assert!(r.results[0].score > r.results[1].score);
    assert!(r.warnings.is_empty());
    assert_eq!(
        llm.embedded.borrow().as_slice(),
        ["fix the index"],
        "the query is not translated"
    );
}

#[test]
fn without_a_client_only_words_count_and_the_check_is_text() {
    let fx = fx();
    fx.put(
        "alpha",
        "SPAI-001",
        "Fix the index",
        None,
        "",
        Some("fix the index"),
    );
    fx.put(
        "alpha",
        "SPAI-002",
        "Deploy the server",
        None,
        "",
        Some("deploy server"),
    );
    let r = fx.search(None, None, 10, "index");
    assert_eq!((ids(&r), r.check), (vec!["SPAI-001"], Check::Text));
    assert_eq!(r.results[0].source, Source::Text);
    assert!(
        r.warnings.iter().any(|w| w.contains("API key")),
        "{:?}",
        r.warnings
    );
    let v = serde_json::to_value(&r).expect("json");
    assert_eq!(v["check"], "text");
    assert_eq!(v["results"][0]["source"], "text");
    assert!(v.get("warnings").is_none());
}

#[test]
fn a_failing_embedding_falls_back_to_words_with_a_warning() {
    let fx = fx();
    fx.put(
        "alpha",
        "SPAI-001",
        "Fix the index",
        None,
        "",
        Some("fix the index"),
    );
    let llm = FakeLlm {
        fail_on: Some("boom".to_string()),
        ..FakeLlm::default()
    };
    let r = fx.search(Some(&llm), None, 10, "index boom");
    assert_eq!(r.check, Check::Text);
    assert!(
        r.warnings.iter().any(|w| w.contains("embedding failed")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn czech_query_finds_the_czech_title_and_the_body() {
    let fx = fx();
    fx.put(
        "alpha",
        "SPAI-001",
        "Fix the index",
        Some("Opravit rejstřík"),
        "",
        None,
    );
    fx.put(
        "alpha",
        "SPAI-002",
        "Other",
        None,
        "mentions the rejstrik in the body",
        None,
    );
    let r = fx.search(None, None, 10, "rejstřík");
    assert_eq!(ids(&r).len(), 2);
    assert_eq!(
        r.results[0]
            .title_cs
            .as_deref()
            .or(Some(&r.results[0].title)),
        Some("Opravit rejstřík")
    );
}

#[test]
fn project_filter_and_limit() {
    let fx = fx();
    fx.put(
        "alpha",
        "SPAI-001",
        "Fix the index",
        None,
        "",
        Some("fix the index"),
    );
    fx.put(
        "beta",
        "SPAI-002",
        "Fix the index too",
        None,
        "",
        Some("fix the index too"),
    );
    fx.put(
        "beta",
        "SPAI-003",
        "Fix index again",
        None,
        "",
        Some("fix index again"),
    );
    let llm = FakeLlm::default();
    let beta = fx.search(Some(&llm), Some("beta"), 10, "fix index");
    assert!(beta.results.iter().all(|h| h.project == "beta") && beta.results.len() == 2);
    let one = fx.search(Some(&llm), None, 1, "fix index");
    assert_eq!(one.results.len(), 1);
    assert!(
        one.results[0]
            .path
            .ends_with("/docs/spai/2026-11-20-SPAI-001-x.md"),
        "{}",
        one.results[0].path
    );
    assert!(!one.results[0].path.contains('\\'));
}

#[test]
fn empty_query_is_usage_and_no_database_is_an_empty_result() {
    let fx = fx();
    let ctx = Ctx {
        projects: &[],
        llm: None,
        db: Some(&fx.db),
        only: None,
        limit: 10,
    };
    assert_eq!(run(&ctx, "  ").expect_err("empty").code(), 2);
    let none = Ctx { db: None, ..ctx };
    let r = run(&none, "index").expect("no db");
    assert!(r.results.is_empty() && !r.warnings.is_empty());
}
