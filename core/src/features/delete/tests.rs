use std::fs;

use super::*;
use crate::shared::entries::testkit::{DONE, DONE_FILE, NEW, NEW_FILE, OLD, OLD_FILE, project};
use crate::shared::infra::db::RecordMeta;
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
    fn delete(&self, id: &str, dry_run: bool) -> Result<Report, CmdError> {
        let ctx = Ctx {
            project: &self.project,
            db: Some(&self.db),
            now: NOW,
            dry_run,
        };
        run(&ctx, id)
    }

    fn dir(&self) -> &std::path::Path {
        &self.project.spai_dir
    }

    fn index(&self) -> serde_json::Value {
        let text = fs::read_to_string(self.dir().join(".index.json")).expect("index");
        serde_json::from_str(&text).expect("json")
    }

    /// The records as an earlier `add` left them in the database.
    fn seed(&self, files: &[(&str, &str)]) {
        let root = root_key(&self.project.root);
        for (file, text) in files {
            let meta = RecordMeta {
                project_root: &root,
                file,
                title_en: Some("English"),
                text_hash: "h",
                file_mtime: 1,
                updated_at: "2026-11-01 10:00:00",
            };
            self.db
                .upsert_record(&meta, &parse_markdown(text))
                .expect("record");
            self.db
                .upsert_vector(&root, file, "m", &[1.0, 0.0], "h")
                .expect("vector");
        }
    }
}

#[test]
fn delete_removes_file_index_row_and_database_rows() {
    let fx = fx(&[(OLD_FILE, OLD), (NEW_FILE, NEW)]);
    fx.seed(&[(OLD_FILE, OLD), (NEW_FILE, NEW)]);
    let r = fx.delete("spai-1", false).expect("delete");
    assert!(r.deleted && r.warnings.is_empty());
    assert_eq!((r.id.as_str(), r.project.as_str()), ("SPAI-001", "alpha"));
    assert_eq!((r.title.as_str(), r.title_cs.as_deref()), ("Old one", None));
    assert!(r.path.ends_with(OLD_FILE) && !r.path.contains('\\'));

    assert!(!fx.dir().join(OLD_FILE).exists());
    assert_eq!(
        fs::read_to_string(fx.dir().join(NEW_FILE)).expect("other"),
        NEW,
        "the other record is unchanged"
    );
    let index = fx.index();
    assert_eq!(index["lastUpdated"], NOW);
    assert_eq!(index["records"].as_array().map(Vec::len), Some(1));
    assert_eq!(index["records"][0]["id"], "SPAI-002");

    let root = root_key(&fx.project.root);
    let texts = fx.db.record_texts(&root).expect("texts");
    assert_eq!(texts.keys().collect::<Vec<_>>(), [NEW_FILE]);
    assert_eq!(fx.db.vector(&root, OLD_FILE, "m").expect("vector"), None);
    assert!(fx.db.search("old", 5).expect("fts").is_empty());
    assert_eq!(fx.db.search("new", 5).expect("fts").len(), 1);
}

#[test]
fn last_id_survives_deleting_the_highest_record() {
    let fx = fx(&[(OLD_FILE, OLD), (NEW_FILE, NEW), (DONE_FILE, DONE)]);
    // An index without `lastId` (older clients) is completed from the files.
    Backlog::at(fx.dir()).rebuild_index(NOW).expect("index");
    assert_eq!(fx.index()["lastId"], "SPAI-003");
    fx.delete("3", false).expect("delete");
    assert_eq!(fx.index()["lastId"], "SPAI-003");
    // The same index with no record file of SPAI-003 left: the next id is 004.
    let backlog = Backlog::at(fx.dir());
    let rec = parse_markdown(DONE);
    let created = backlog.create(rec, "2026-11-20", NOW).expect("create");
    assert_eq!(created.id, "SPAI-004");
    assert_eq!(fx.index()["lastId"], "SPAI-004");
}

#[test]
fn dry_run_changes_nothing() {
    let fx = fx(&[(OLD_FILE, OLD)]);
    fx.seed(&[(OLD_FILE, OLD)]);
    let r = fx.delete("1", true).expect("dry run");
    assert!(!r.deleted);
    assert_eq!(r.id, "SPAI-001");
    assert_eq!(
        fs::read_to_string(fx.dir().join(OLD_FILE)).expect("file"),
        OLD
    );
    assert!(!fx.dir().join(".index.json").exists());
    assert_eq!(
        fx.db.record_count(&root_key(&fx.project.root)).expect("n"),
        1
    );
}

#[test]
fn bad_id_is_usage_and_unknown_id_is_a_failure() {
    let fx = fx(&[(OLD_FILE, OLD)]);
    assert_eq!(fx.delete("9", false).expect_err("unknown").code(), 1);
    assert_eq!(fx.delete("9", true).expect_err("unknown dry").code(), 1);
    assert_eq!(fx.delete("x1", false).expect_err("bad").code(), 2);
    assert_eq!(
        fs::read_to_string(fx.dir().join(OLD_FILE)).expect("file"),
        OLD
    );
}

#[test]
fn a_missing_database_still_deletes_the_file() {
    let fx = fx(&[(OLD_FILE, OLD)]);
    let ctx = Ctx {
        project: &fx.project,
        db: None,
        now: NOW,
        dry_run: false,
    };
    assert!(run(&ctx, "1").expect("delete").deleted);
    assert!(!fx.dir().join(OLD_FILE).exists());
}
