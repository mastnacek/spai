use std::fs;

use super::*;

use crate::shared::entries::testkit::project;
use crate::shared::infra::db::RecordMeta;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::record::parse_markdown;

pub(super) const NOW: &str = "2026-11-20 12:00:00";

pub(super) fn text(id: &str, title: &str, extra: &str) -> String {
    format!(
        "---\ntype: Todo\ntitle: \"{title}\"\ntimestamp: 2026-11-01 10:00:00\nstatus: todo\n{extra}spai_symbol: '.'\narea: Notes\n---\n\n# {id}: {title}\n\n. {title}\n"
    )
}

pub(super) fn name(day: u32, id: u32, slug: &str) -> String {
    format!("2026-11-{day:02}-SPAI-{id:03}-{slug}.md")
}

pub(super) struct Fx {
    _t: TestDir,
    pub project: Project,
    pub db: Db,
}

pub(super) fn fx(files: &[(String, String)]) -> Fx {
    let t = TestDir::new();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();
    let project = project(&t, "alpha", &refs);
    let db = Db::open(&t.path().join("central/index.db")).expect("db");
    let root = root_key(&project.root);
    for (file, content) in files {
        let meta = RecordMeta {
            project_root: &root,
            file,
            title_en: Some("English"),
            text_hash: "h",
            file_mtime: 1,
            updated_at: "2026-11-01 10:00:00",
        };
        db.upsert_record(&meta, &parse_markdown(content))
            .expect("record");
        db.upsert_vector(&root, file, "m", &[1.0, 0.0], "h")
            .expect("vector");
    }
    Backlog::at(&project.spai_dir)
        .rebuild_index(NOW)
        .expect("index");
    Fx { _t: t, project, db }
}

impl Fx {
    pub(super) fn ctx(&self, dry_run: bool, force: bool) -> Ctx<'_> {
        Ctx {
            project: &self.project,
            db: Some(&self.db),
            now: NOW,
            dry_run,
            force,
        }
    }

    pub(super) fn dir(&self) -> &std::path::Path {
        &self.project.spai_dir
    }

    pub(super) fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.dir())
            .expect("dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".md"))
            .collect();
        names.sort();
        names
    }

    pub(super) fn read(&self, file: &str) -> String {
        fs::read_to_string(self.dir().join(file)).expect("read")
    }

    pub(super) fn index(&self) -> serde_json::Value {
        serde_json::from_str(&self.read(".index.json")).expect("json")
    }

    pub(super) fn snapshot(&self) -> Vec<(String, String)> {
        let mut all: Vec<_> = fs::read_dir(self.dir())
            .expect("dir")
            .map(|e| {
                let n = e.expect("entry").file_name().to_string_lossy().into_owned();
                (n.clone(), self.read(&n))
            })
            .collect();
        all.sort();
        all
    }
}

/// SPAI-001 twice (a, b), SPAI-002 once.
pub(super) fn pair() -> Vec<(String, String)> {
    vec![
        (name(1, 1, "alpha"), text("SPAI-001", "Alpha", "")),
        (name(2, 1, "beta"), text("SPAI-001", "Beta", "")),
        (name(3, 2, "gamma"), text("SPAI-002", "Gamma", "")),
    ]
}

#[test]
fn single_renumber_changes_file_heading_index_last_id_and_database() {
    let fx = fx(&pair());
    let r = run(&fx.ctx(false, false), &name(2, 1, "beta")).expect("renumber");
    assert!(r.renumbered);
    assert_eq!(r.moves.len(), 1);
    assert_eq!(
        (r.moves[0].old_id.as_str(), r.moves[0].new_id.as_str()),
        ("SPAI-001", "SPAI-003")
    );
    assert_eq!(r.moves[0].new_file, name(2, 3, "beta"));
    let mut expected = vec![name(1, 1, "alpha"), name(3, 2, "gamma"), name(2, 3, "beta")];
    expected.sort();
    assert_eq!(fx.files(), expected);
    let moved = fx.read(&name(2, 3, "beta"));
    assert!(moved.contains("\n# SPAI-003: Beta\n"), "{moved}");
    assert!(moved.contains("area: Notes\n"), "unknown key kept");
    let index = fx.index();
    assert_eq!(index["lastId"], "SPAI-003");
    let ids: Vec<&str> = index["records"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| r["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids.iter().filter(|i| **i == "SPAI-001").count(), 1);
    assert!(ids.contains(&"SPAI-003"));
    let root = root_key(&fx.project.root);
    let texts = fx.db.record_texts(&root).expect("texts");
    assert!(texts.contains_key(&name(2, 3, "beta")));
    assert!(!texts.contains_key(&name(2, 1, "beta")));
    assert!(
        fx.db
            .vector(&root, &name(2, 3, "beta"), "m")
            .expect("v")
            .is_some()
    );
    assert!(
        fx.db
            .vector(&root, &name(2, 1, "beta"), "m")
            .expect("v")
            .is_none()
    );
    assert_eq!(fx.db.search("beta", 5).expect("fts").len(), 1);
    assert_eq!(
        fx.db.search("beta", 5).expect("fts")[0].file,
        name(2, 3, "beta")
    );
}

#[test]
fn unique_id_is_refused_with_usage_error_and_force_renumbers() {
    let fx = fx(&pair());
    let before = fx.snapshot();
    let err = run(&fx.ctx(false, false), &name(3, 2, "gamma")).expect_err("refused");
    assert_eq!(err.code(), 2);
    assert!(err.to_string().contains("ID není duplicitní"), "{err}");
    assert_eq!(fx.snapshot(), before, "nothing written");
    let r = run(&fx.ctx(false, true), &name(3, 2, "gamma")).expect("forced");
    assert_eq!(r.moves[0].new_id, "SPAI-003");
}

#[test]
fn frontmatter_id_key_follows() {
    let files = vec![
        (name(1, 1, "alpha"), text("SPAI-001", "Alpha", "")),
        (
            name(2, 1, "beta"),
            text("SPAI-001", "Beta", "id: SPAI-001\n"),
        ),
    ];
    let fx = fx(&files);
    run(&fx.ctx(false, false), &name(2, 1, "beta")).expect("renumber");
    assert!(fx.read(&name(2, 2, "beta")).contains("\nid: SPAI-002\n"));
}
