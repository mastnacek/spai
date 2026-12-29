use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::shared::infra::db::root_key;
use crate::shared::infra::openrouter::fake::{FakeLlm, vector_of};
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::infra::vectors::cosine;

pub(super) const NOW: &str = "2026-11-20 09:30:00";

pub(super) struct Fx {
    pub(super) t: TestDir,
    pub(super) db: Db,
    pub(super) projects: Vec<Project>,
}

pub(super) fn fx() -> Fx {
    let t = TestDir::new();
    let mut projects = Vec::new();
    for name in ["alpha", "other"] {
        let root = t.path().join(name);
        fs::create_dir_all(root.join(".git")).expect("git");
        projects.push(Project {
            name: name.to_string(),
            spai_dir: root.join("docs/spai"),
            root,
        });
    }
    let db = Db::open(&t.path().join("central/index.db")).expect("db");
    Fx { t, db, projects }
}

impl Fx {
    pub(super) fn root(&self, name: &str) -> PathBuf {
        self.t.path().join(name)
    }

    pub(super) fn files(&self, name: &str) -> Vec<String> {
        let dir = self.root(name).join("docs/spai");
        let mut names: Vec<String> = fs::read_dir(dir)
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n.ends_with(".md"))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    pub(super) fn add_in(
        &self,
        llm: Option<&dyn Llm>,
        limits: Thresholds,
        input: &Input,
    ) -> Result<Report, AddError> {
        let cwd = self.root("alpha");
        let ctx = Ctx {
            cwd: &cwd,
            projects: &self.projects,
            llm,
            db: Some(&self.db),
            limits,
            now: NOW,
        };
        run(&ctx, input)
    }

    pub(super) fn add(&self, llm: Option<&dyn Llm>, text: &str) -> Result<Report, AddError> {
        let input = Input {
            text,
            project: None,
            force: false,
            source: None,
            after: &[],
        };
        self.add_in(llm, Thresholds::from_percent(85, 80), &input)
    }
}

pub(super) fn force(text: &str) -> Input<'_> {
    Input {
        text,
        project: None,
        force: true,
        source: None,
        after: &[],
    }
}

#[test]
fn duplicate_in_another_project_stops_the_write_and_force_writes() {
    let fx = fx();
    let llm = FakeLlm::default();
    let first = fx.add(Some(&llm), "Fix the index @other").expect("first");
    assert_eq!(
        (first.written, first.id.as_deref()),
        (true, Some("SPAI-001"))
    );
    assert_eq!(fx.files("other").len(), 1);

    let second = fx.add(Some(&llm), "Fix the index").expect("second");
    assert!(!second.written && second.exit_code() == 3);
    assert_eq!(second.id, None);
    assert_eq!(second.duplicates.len(), 1);
    let d = &second.duplicates[0];
    assert_eq!(
        (d.project.as_str(), d.id.as_str(), d.score),
        ("other", "SPAI-001", 1.0)
    );
    assert!(Path::new(&d.path).is_file(), "{}", d.path);
    assert_eq!(second.check, Check::Vector);
    assert!(
        !fx.root("alpha").join("docs/spai").exists(),
        "nothing written"
    );

    let forced = fx
        .add_in(
            Some(&llm),
            Thresholds::from_percent(85, 80),
            &force("Fix the index"),
        )
        .expect("forced");
    assert!(forced.written && forced.exit_code() == 0);
    assert_eq!(
        forced.id.as_deref(),
        Some("SPAI-001"),
        "the refused add used no id"
    );
    assert_eq!(fx.files("alpha").len(), 1);
}

#[test]
fn related_records_are_only_listed() {
    let fx = fx();
    let llm = FakeLlm::default();
    fx.add(Some(&llm), "Fix the index @other").expect("first");
    let a = vector_of("Note: Fix the index []");
    let b = vector_of("Note: Fix the queue now []");
    let c = cosine(&a, &b);
    assert!(c > 0.1 && c < 0.99, "{c}");
    let limits = Thresholds {
        duplicate: 0.995,
        related: c - 0.01,
    };
    let input = Input {
        text: "Fix the queue now",
        project: None,
        force: false,
        source: None,
        after: &[],
    };
    let r = fx.add_in(Some(&llm), limits, &input).expect("related");
    assert!(r.written && r.duplicates.is_empty());
    assert_eq!(r.related.len(), 1);
    assert_eq!(r.related[0].project, "other");
}

#[test]
fn czech_input_is_stored_in_english_with_the_original() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx
        .add(Some(&llm), ". Opravit rejstřík :bug:\nvíc textu")
        .expect("add");
    assert_eq!(r.title, "en(Opravit rejstřík)");
    assert_eq!(r.title_cs.as_deref(), Some("Opravit rejstřík"));
    assert!(r.pending.is_empty());
    let text = fs::read_to_string(r.path.expect("path")).expect("file");
    for part in [
        "title: \"en(Opravit rejstřík)\"",
        "title_cs: \"Opravit rejstřík\"",
        "lang: en",
        "source: spai",
        "tags: [bug]",
        "víc textu\n\n## Původní znění\n\nOpravit rejstřík",
        "  project: alpha",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert_eq!(*llm.embedded.borrow(), ["Todo: en(Opravit rejstřík) [bug]"]);
}

#[test]
fn english_input_is_not_translated_to_english() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx
        .add(Some(&llm), ". Fix the index !high @2026-12-24")
        .expect("add");
    assert_eq!(r.title, "Fix the index");
    assert_eq!(r.title_cs.as_deref(), Some("cs(Fix the index)"));
    assert_eq!(
        *llm.translated.borrow(),
        ["Fix the index"],
        "only the Czech title"
    );
    let text = fs::read_to_string(r.path.expect("path")).expect("file");
    assert!(text.contains("  priority: high") && text.contains("  deadline: 2026-12-24"));
    assert!(!text.contains("Původní znění"));
}

#[test]
fn project_token_option_and_unknown_project() {
    let fx = fx();
    let llm = FakeLlm::default();
    fx.add(Some(&llm), "Fix the index @Other").expect("by name");
    assert_eq!((fx.files("other").len(), fx.files("alpha").len()), (1, 0));

    let other = fx.root("alpha");
    let input = Input {
        text: "Write the docs @other",
        project: Some(&other),
        force: false,
        source: Some("agent-x"),
        after: &[],
    };
    let r = fx
        .add_in(Some(&llm), Thresholds::from_percent(85, 80), &input)
        .expect("--project wins");
    assert_eq!(r.project, "alpha");
    assert_eq!(fx.files("alpha").len(), 1);
    let text = fs::read_to_string(r.path.expect("path")).expect("file");
    assert!(text.contains("source: agent-x"));

    let calls = llm.embedded.borrow().len();
    let err = fx
        .add(Some(&llm), "Another thing @nope")
        .expect_err("unknown");
    assert_eq!(err.code(), 2);
    assert!(err.to_string().contains("alpha, other"), "{err}");
    assert_eq!(
        llm.embedded.borrow().len(),
        calls,
        "no call before the project is known"
    );
    assert_eq!((fx.files("other").len(), fx.files("alpha").len()), (1, 1));
    let blank = fx.add(Some(&llm), "  ").expect_err("empty");
    assert_eq!(blank.code(), 2);
}

#[test]
fn offline_write_is_pending_and_compared_by_title() {
    let fx = fx();
    let first = fx.add(None, "Fix the index").expect("offline");
    assert!(first.written);
    assert_eq!(first.pending, ["translate_cs", "embed"]);
    assert_eq!(first.check, Check::Text);
    assert!(!first.warnings.is_empty());
    let text = fs::read_to_string(first.path.expect("path")).expect("file");
    assert!(text.contains("pending: [translate_cs, embed]"));

    let again = fx.add(None, "fix THE index!").expect("again");
    assert!(!again.written);
    assert_eq!(again.check, Check::Text);
    assert_eq!(again.duplicates.len(), 1);
    assert_eq!(again.duplicates[0].score, 1.0);
    assert_eq!(fx.files("alpha").len(), 1);

    let cs = fx.add(None, "Opravit rejstřík").expect("czech offline");
    assert_eq!(cs.pending, ["translate_en", "embed"]);
    assert_eq!(cs.title, "Opravit rejstřík");
    assert_eq!(cs.title_cs.as_deref(), Some("Opravit rejstřík"));
}

#[test]
fn database_gets_the_record_and_the_computed_vector() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx.add(Some(&llm), "? Fix the index").expect("add");
    let root = root_key(&fx.root("alpha"));
    assert_eq!(fx.db.record_count(&root).expect("count"), 1);
    let file = fs::read_dir(fx.root("alpha").join("docs/spai"))
        .expect("dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.ends_with(".md"))
        .expect("md");
    assert!(r.path.is_some_and(|p| p.ends_with(&file)));
    let stored = fx.db.vector(&root, &file, "fake/embed").expect("vector");
    assert_eq!(stored, Some(vector_of("Idea: Fix the index []")));
    assert_eq!(
        llm.embedded.borrow().len(),
        1,
        "the vector is not computed twice"
    );
    assert_eq!(fx.db.search("index", 5).expect("fts").len(), 1);
    let index = fs::read_to_string(fx.root("alpha").join("docs/spai/.index.json")).expect("index");
    assert!(
        index.contains("\"lastUpdated\": \"2026-11-20 09:30:00\""),
        "{index}"
    );
}
