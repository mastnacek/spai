use std::collections::HashSet;

use super::*;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::record::SpaiRecord;

const ROOT: &str = "C:/p/demo";
const MODEL: &str = "m/one";

fn meta<'a>(file: &'a str, title_en: Option<&'a str>, hash: &'a str) -> RecordMeta<'a> {
    RecordMeta {
        project_root: ROOT,
        file,
        title_en,
        text_hash: hash,
        file_mtime: 7,
        updated_at: "2026-11-19 12:00:00",
    }
}

fn open(t: &TestDir) -> Db {
    Db::open(&t.path().join("nested/dir/index.db")).expect("open")
}

#[test]
fn opens_an_empty_database_with_the_current_version_and_reopens_it() {
    let t = TestDir::new();
    let path = t.path().join("nested/dir/index.db");
    let db = Db::open(&path).expect("open");
    assert_eq!(db.version().expect("version"), SCHEMA_VERSION);
    assert_eq!(db.record_count(ROOT).expect("count"), 0);
    drop(db);
    let again = Db::open(&path).expect("reopen");
    assert_eq!(again.version().expect("version"), SCHEMA_VERSION);
    let mode: String = again
        .conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .expect("mode");
    assert_eq!(mode, "wal");
}

#[test]
fn newer_schema_is_refused_and_missing_file_is_none() {
    let t = TestDir::new();
    let path = t.path().join("index.db");
    assert!(Db::open_existing(&path).expect("missing").is_none());
    assert!(!path.exists(), "open_existing creates nothing");
    drop(Db::open(&path).expect("open"));
    assert!(Db::open_existing(&path).expect("existing").is_some());
    let conn = rusqlite::Connection::open(&path).expect("raw");
    conn.pragma_update(None, "user_version", 9).expect("set");
    drop(conn);
    assert!(Db::open(&path).expect_err("too new").contains("version 9"));
    assert!(Db::open_existing(&path).is_err());
}

#[test]
fn upsert_is_idempotent_and_replaces() {
    let t = TestDir::new();
    let db = open(&t);
    let mut r = SpaiRecord::new("SPAI-001", "Fix the index");
    r.tags = vec!["a".into(), "b".into()];
    for _ in 0..2 {
        db.upsert_record(&meta("a.md", Some("Fix the index"), "h1"), &r)
            .expect("upsert");
    }
    assert_eq!(db.record_count(ROOT).expect("count"), 1);
    let fts: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM records_fts", [], |r| r.get(0))
        .expect("fts");
    assert_eq!(fts, 1);
    db.upsert_record(&meta("a.md", None, "h2"), &r)
        .expect("again");
    let texts = db.record_texts(ROOT).expect("texts");
    assert_eq!(texts.len(), 1);
    assert_eq!(
        texts["a.md"],
        StoredText {
            text_hash: "h2".into(),
            title_en: None
        }
    );
}

#[test]
fn vectors_are_kept_per_model_and_round_trip() {
    let t = TestDir::new();
    let db = open(&t);
    db.upsert_vector(ROOT, "a.md", MODEL, &[1.0, -2.5, 0.125], "h1")
        .expect("one");
    db.upsert_vector(ROOT, "a.md", "m/two", &[9.0], "h1")
        .expect("two");
    db.upsert_vector(ROOT, "a.md", MODEL, &[3.0, 4.0], "h2")
        .expect("new text");
    assert_eq!(
        db.vector(ROOT, "a.md", MODEL).expect("v"),
        Some(vec![3.0, 4.0])
    );
    assert_eq!(
        db.vector(ROOT, "a.md", "m/two").expect("v"),
        Some(vec![9.0])
    );
    assert_eq!(db.vector(ROOT, "b.md", MODEL).expect("v"), None);
    assert_eq!(db.vector_hashes(ROOT, MODEL).expect("h")["a.md"], "h2");
    assert_eq!(db.models_of(ROOT).expect("models"), ["m/one", "m/two"]);
}

#[test]
fn vectors_of_joins_records_and_ignores_other_models() {
    let t = TestDir::new();
    let db = open(&t);
    let mut r = SpaiRecord::new("SPAI-002", "Opravit");
    r.tags = vec!["x".into()];
    db.upsert_record(&meta("a.md", Some("Fix"), "h"), &r)
        .expect("rec");
    db.upsert_vector(ROOT, "a.md", MODEL, &[1.0, 2.0], "h")
        .expect("v");
    db.upsert_vector(ROOT, "orphan.md", MODEL, &[1.0], "h")
        .expect("orphan");
    db.upsert_vector(ROOT, "a.md", "m/two", &[5.0], "h")
        .expect("other");
    let rows = db.vectors_of(ROOT, MODEL).expect("rows");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "SPAI-002");
    assert_eq!(rows[0].title_en.as_deref(), Some("Fix"));
    assert_eq!(rows[0].tags, ["x"]);
    assert_eq!(rows[0].vector, [1.0, 2.0]);
    assert!(db.vectors_of("other", MODEL).expect("none").is_empty());
}

#[test]
fn prune_removes_every_row_of_gone_files_only() {
    let t = TestDir::new();
    let db = open(&t);
    for f in ["a.md", "b.md"] {
        let r = SpaiRecord::new("SPAI-001", "title");
        db.upsert_record(&meta(f, Some("title"), "h"), &r)
            .expect("rec");
        db.upsert_vector(ROOT, f, MODEL, &[1.0], "h").expect("vec");
    }
    let keep: HashSet<String> = ["a.md".to_string()].into();
    assert_eq!(db.prune(ROOT, &keep).expect("prune"), 1);
    assert_eq!(db.record_count(ROOT).expect("count"), 1);
    assert_eq!(db.vector_hashes(ROOT, MODEL).expect("h").len(), 1);
    assert!(
        db.search("title", 10)
            .expect("hits")
            .iter()
            .all(|h| h.file == "a.md")
    );
    assert_eq!(db.prune(ROOT, &keep).expect("again"), 0);
}

#[test]
fn full_text_finds_czech_and_english_titles_body_and_ignores_accents() {
    let t = TestDir::new();
    let db = open(&t);
    let mut r = SpaiRecord::new("SPAI-001", "Opravit rejstřík");
    r.title_cs = Some("Opravit rejstřík".into());
    r.body = "details about the ledger".into();
    db.upsert_record(&meta("a.md", Some("Fix the index"), "h"), &r)
        .expect("rec");
    let other = SpaiRecord::new("SPAI-002", "Unrelated");
    db.upsert_record(&meta("b.md", Some("Unrelated"), "h"), &other)
        .expect("rec");
    for q in ["rejstřík", "rejstrik", "index", "Fix INDEX", "ledger"] {
        let hits = db.search(q, 10).expect("search");
        assert_eq!(hits.len(), 1, "{q}");
        assert_eq!(hits[0].file, "a.md");
        assert_eq!(hits[0].project_root, ROOT);
    }
    assert!(
        db.search("index ledger nothing", 10)
            .expect("and")
            .is_empty()
    );
    assert!(db.search("  \"*  ", 10).expect("empty").is_empty());
}

#[test]
fn path_follows_env() {
    use std::path::PathBuf;
    let env = Env {
        db: Some(PathBuf::from("x/y.db")),
        local_appdata: Some(PathBuf::from("L")),
        ..Env::default()
    };
    assert_eq!(db_path(&env), Some(PathBuf::from("x/y.db")));
    let env = Env {
        local_appdata: Some(PathBuf::from("L")),
        ..Env::default()
    };
    assert_eq!(
        db_path(&env),
        Some(PathBuf::from("L").join("spai").join("index.db"))
    );
    assert_eq!(db_path(&Env::default()), None);
    assert_eq!(root_key(Path::new("C:\\a\\b\\")), "C:/a/b");
}
