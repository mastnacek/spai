//! Shared fixtures and the report-level behaviour: clean backlog, exit codes, database.

use std::fs;

use super::*;
use crate::shared::entries::testkit::project;
use crate::shared::infra::db::{Db, RecordMeta, root_key};
use crate::shared::infra::store::Backlog;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::record::parse_markdown;

pub(super) const NOW: &str = "2026-11-20 12:00:00";
pub(super) const MODEL: &str = "fake/embed";

/// A record file like pi-spai writes it: `status`, its `symbol` and the first body line `line`.
pub(super) fn text(n: u32, status: &str, symbol: &str, line: &str) -> String {
    format!(
        "---\ntype: Todo\ntitle: \"T{n}\"\ntimestamp: 2026-11-1{n} 10:00:00\nstatus: {status}\n\
         spai_symbol: '{symbol}'\narea: Notes\n---\n\n# SPAI-00{n}: T{n}\n\n{line}T{n}\n\nbody {n}\n"
    )
}

pub(super) fn name(n: u32) -> String {
    format!("2026-11-1{n}-SPAI-00{n}-t{n}.md")
}

/// The three records of a clean backlog.
pub(super) fn clean() -> Vec<(String, String)> {
    vec![
        (name(1), text(1, "todo", ".", ". ")),
        (name(2), text(2, "done", "x", "x ")),
        (name(3), text(3, "working", "/", "/ ")),
    ]
}

pub(super) struct Fx {
    pub t: TestDir,
    pub project: Project,
}

/// A project with these files and an index built from them.
pub(super) fn fx(files: &[(String, String)]) -> Fx {
    let t = TestDir::new();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();
    let project = project(&t, "alpha", &refs);
    Backlog::at(&project.spai_dir)
        .rebuild_index(NOW)
        .expect("index");
    Fx { t, project }
}

impl Fx {
    pub fn check(&self, fix: bool) -> Report {
        let ctx = Ctx {
            db: None,
            model: MODEL,
            fix,
            now: NOW,
        };
        run(std::slice::from_ref(&self.project), &ctx)
    }

    /// The index follows the files again (a test edits a record on purpose).
    pub fn reindex(&self) {
        Backlog::at(&self.project.spai_dir)
            .rebuild_index(NOW)
            .expect("index");
    }

    pub fn path(&self, file: &str) -> std::path::PathBuf {
        self.project.spai_dir.join(file)
    }

    pub fn write(&self, file: &str, content: &str) {
        fs::write(self.path(file), content).expect("write");
    }

    pub fn read(&self, file: &str) -> String {
        fs::read_to_string(self.path(file)).expect("read")
    }

    /// Names of all files in the backlog folder, sorted.
    pub fn listing(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.project.spai_dir)
            .expect("dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

/// `(code, file)` of every finding.
pub(super) fn found(r: &Report) -> Vec<(&str, &str)> {
    r.findings
        .iter()
        .map(|f| (f.code, f.file.as_str()))
        .collect()
}

#[test]
fn a_clean_backlog_has_no_findings_and_exit_code_0() {
    let f = fx(&clean());
    let r = f.check(false);
    assert_eq!(found(&r), []);
    assert_eq!((r.errors, r.warnings, r.exit_code()), (0, 0, 0));
    assert_eq!(r.projects, ["alpha"]);
}

#[test]
fn errors_give_exit_code_4_and_warnings_alone_give_0() {
    let f = fx(&clean());
    f.write(&name(1), &text(1, "todo", ".", "x "));
    let r = f.check(false);
    assert_eq!((r.errors, r.warnings, r.exit_code()), (1, 0, 4));
    f.write(
        &name(1),
        &text(1, "todo", ".", ". ").replace("status: todo", "status: fuckup"),
    );
    f.reindex();
    let r = f.check(false);
    assert_eq!(found(&r), [("status-unknown", name(1).as_str())]);
    assert_eq!((r.errors, r.warnings, r.exit_code()), (0, 1, 0));
}

#[test]
fn json_has_findings_and_fixed() {
    let f = fx(&clean());
    f.write(&name(1), &text(1, "todo", "x", ". "));
    let v = serde_json::to_value(f.check(false)).expect("json");
    assert_eq!(v["findings"][0]["code"], "symbol-mismatch");
    assert_eq!(v["findings"][0]["severity"], "error");
    assert_eq!(v["findings"][0]["fix"], "spai check --fix");
    assert!(v["fixed"].as_array().expect("fixed").is_empty());
}

#[test]
fn a_check_without_fix_changes_no_file() {
    let f = fx(&clean());
    f.write(&name(1), &text(1, "todo", "x", "x "));
    let before: Vec<String> = f.listing().iter().map(|n| f.read(n)).collect();
    f.check(false);
    let after: Vec<String> = f.listing().iter().map(|n| f.read(n)).collect();
    assert_eq!(before, after);
}

#[test]
fn the_database_is_compared_by_file_and_vector() {
    let f = fx(&clean());
    let db = Db::open(&f.t.path().join("index.db")).expect("db");
    let root = root_key(&f.project.root);
    let ctx = |db| Ctx {
        db: Some(db),
        model: MODEL,
        fix: false,
        now: NOW,
    };
    let r = run(std::slice::from_ref(&f.project), &ctx(&db));
    assert_eq!(
        r.findings
            .iter()
            .filter(|x| x.code == "db-record-missing")
            .count(),
        3
    );
    assert_eq!((r.errors, r.warnings, r.exit_code()), (0, 3, 0));
    assert!(r.findings.iter().all(|x| x.fix == Some(FIX_REINDEX)));

    for n in 1..=2 {
        let file = name(n);
        let meta = RecordMeta {
            project_root: &root,
            file: &file,
            title_en: None,
            text_hash: "h",
            file_mtime: 0,
            updated_at: NOW,
        };
        db.upsert_record(&meta, &parse_markdown(&f.read(&file)))
            .expect("record");
    }
    db.upsert_vector(&root, &name(1), MODEL, &[1.0, 0.0], "h")
        .expect("vector");
    let r = run(std::slice::from_ref(&f.project), &ctx(&db));
    assert_eq!(
        found(&r),
        [
            ("db-vector-missing", name(2).as_str()),
            ("db-record-missing", name(3).as_str())
        ]
    );
}
