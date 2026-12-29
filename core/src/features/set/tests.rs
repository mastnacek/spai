use std::fs;

use super::*;
use crate::shared::entries::testkit::{NEW, NEW_FILE, OLD, OLD_FILE, project};
use crate::shared::infra::db::{RecordMeta, root_key};
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::record::parse_markdown;

const NOW: &str = "2026-11-20 12:00:00";

struct Fx {
    _t: TestDir,
    project: Project,
    db: Db,
}

fn fx(files: &[(&str, &str)]) -> Fx {
    let t = TestDir::new();
    let project = project(&t, "alpha", files);
    let db = Db::open(&t.path().join("central/index.db")).expect("db");
    Fx { _t: t, project, db }
}

impl Fx {
    fn set(&self, id: &str, status: &str) -> Result<Report, CmdError> {
        let ctx = Ctx {
            project: &self.project,
            db: Some(&self.db),
            now: NOW,
            evidence: None,
            source: "spai",
        };
        run(&ctx, id, status)
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.project.spai_dir.join(name)).expect("file")
    }

    /// The record as an earlier `add` or `reindex` left it in the database.
    fn seed(&self, file: &str, text: &str) {
        let root = root_key(&self.project.root);
        let meta = RecordMeta {
            project_root: &root,
            file,
            title_en: Some("Old one (English)"),
            text_hash: "hash-1",
            file_mtime: 1,
            updated_at: "2026-11-01 10:00:00",
        };
        self.db
            .upsert_record(&meta, &parse_markdown(text))
            .expect("record");
        self.db
            .upsert_vector(&root, file, "m", &[1.0, 0.0], "hash-1")
            .expect("vector");
    }
}

#[test]
fn set_changes_status_prefix_and_symbol_and_nothing_else() {
    let fx = fx(&[(OLD_FILE, OLD)]);
    fx.seed(OLD_FILE, OLD);
    let r = fx.set("SPAI-001", "done").expect("set");
    assert!(r.changed && r.warnings.is_empty());
    assert_eq!(
        (
            r.from.as_str(),
            r.entry.status.as_str(),
            r.entry.symbol.as_str()
        ),
        ("todo", "done", "x")
    );

    let expected = OLD
        .replace("status: todo", "status: done")
        .replace("spai_symbol: '.'", "spai_symbol: 'x'")
        .replace("\n. Old one", "\nx Old one");
    assert_eq!(
        fx.file(OLD_FILE),
        expected,
        "unknown keys, plan and the rest stay"
    );
    assert!(
        fx.file(OLD_FILE)
            .contains("area: Notes\nnotes_unid: ABC123")
    );

    let index = fs::read_to_string(fx.project.spai_dir.join(".index.json")).expect("index");
    let v: serde_json::Value = serde_json::from_str(&index).expect("json");
    assert_eq!(v["lastUpdated"], NOW);
    assert_eq!(
        (
            v["records"][0]["status"].as_str(),
            v["records"][0]["symbol"].as_str()
        ),
        (Some("done"), Some("x"))
    );
    assert_eq!(v["records"][0]["steps"]["done"], 1);

    let root = root_key(&fx.project.root);
    let row = fx.db.title_candidates().expect("rows").remove(0);
    assert_eq!(
        (row.status.as_str(), row.title_en.as_deref()),
        ("done", Some("Old one (English)"))
    );
    let texts = fx.db.record_texts(&root).expect("texts");
    assert_eq!(
        texts[OLD_FILE].text_hash, "hash-1",
        "the hash of the vector text is kept"
    );
    assert_eq!(
        fx.db.vector(&root, OLD_FILE, "m").expect("vector"),
        Some(vec![1.0, 0.0])
    );
    assert_eq!(fx.db.search("old", 5).expect("fts").len(), 1);
}

#[test]
fn symbols_and_inbox_and_waiting() {
    let fx = fx(&[(OLD_FILE, OLD)]);
    let r = fx.set("1", "z").expect("cancel");
    assert_eq!(
        (r.entry.status.as_str(), r.entry.symbol.as_str()),
        ("cancelled", "z")
    );
    assert!(fx.file(OLD_FILE).contains("\nz Old one !high :a:b:\n"));
    fx.set("1", "/.").expect("waiting");
    assert!(
        fx.file(OLD_FILE).contains("status: waiting") && fx.file(OLD_FILE).contains("\n/. Old one")
    );
    let r = fx.set("1", "#").expect("inbox");
    assert_eq!(
        (r.entry.status.as_str(), r.entry.symbol.as_str()),
        ("inbox", "")
    );
    let text = fx.file(OLD_FILE);
    assert!(!text.contains("spai_symbol"), "{text}");
    assert!(text.contains("\n# Old one !high :a:b:\n"), "{text}");
    fx.set("SPAI-1", "todo").expect("back");
    assert_eq!(fx.file(OLD_FILE), OLD, "a round trip gives the file back");
}

#[test]
fn the_same_status_writes_nothing() {
    let fx = fx(&[(OLD_FILE, OLD)]);
    let r = fx.set("1", "todo").expect("same");
    assert!(!r.changed);
    assert_eq!(fx.file(OLD_FILE), OLD);
    assert!(!fx.project.spai_dir.join(".index.json").exists());
    assert!(fx.db.title_candidates().expect("rows").is_empty());
}

#[test]
fn bad_status_is_usage_and_unknown_id_is_a_failure() {
    let fx = fx(&[(OLD_FILE, OLD)]);
    let e = fx.set("1", "finished").expect_err("status");
    assert_eq!(e.code(), 2);
    assert_eq!(fx.set("9", "done").expect_err("id").code(), 1);
    assert_eq!(fx.set("x1", "done").expect_err("bad id").code(), 2);
    assert_eq!(fx.file(OLD_FILE), OLD);
}

#[test]
fn a_body_without_a_spai_line_keeps_its_text() {
    let plain = NEW.replace("\n? New one\n", "\nJust prose.\n- [ ] not a spai line\n");
    let fx = fx(&[(NEW_FILE, &plain)]);
    fx.set("2", "done").expect("set");
    let text = fx.file(NEW_FILE);
    assert!(
        text.contains("status: done") && text.contains("spai_symbol: 'x'"),
        "{text}"
    );
    assert!(
        text.ends_with("\nJust prose.\n- [ ] not a spai line\n"),
        "{text}"
    );
}
