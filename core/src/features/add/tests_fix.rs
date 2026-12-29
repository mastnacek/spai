//! Fixes after the first real `spai add`: the SPAI line in the body, `/` in
//! paths, whole-word slugs, and the duplicate check under the lock.

use std::fs;
use std::sync::Barrier;

use super::tests::{NOW, force, fx};
use super::*;
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::kernel::model::Status;
use crate::shared::kernel::record::parse_markdown;
use crate::shared::kernel::syntax::{parse_inline_meta, parse_spai};

#[test]
fn the_body_holds_the_spai_line_like_a_pi_spai_record() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx
        .add(
            Some(&llm),
            "? Evaluate Code Mode @alpha !high :claude-code:code-mode:\n\nCode Mode details.",
        )
        .expect("add");
    let text = fs::read_to_string(r.path.expect("path")).expect("file");
    assert!(
        text.ends_with(
            "# SPAI-001: Evaluate Code Mode\n\n? Evaluate Code Mode !high @alpha :claude-code:code-mode:\n\nCode Mode details.\n"
        ),
        "{text}"
    );
    let record = parse_markdown(&text);
    let parsed = parse_spai(&record.body, None, 2026);
    assert_eq!(
        (parsed.status, parsed.title.as_str()),
        (Status::Idea, "Evaluate Code Mode")
    );
    let meta = parse_inline_meta(record.body.lines().next().unwrap_or_default(), 2026);
    assert_eq!(meta.tags, ["claude-code", "code-mode"]);
    assert_eq!(meta.project.as_deref(), Some("alpha"));
}

#[test]
fn the_line_of_a_translated_record_has_the_english_title_before_the_original() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx
        .add(Some(&llm), ". Opravit rejstřík :bug:\nvíc textu")
        .expect("add");
    let text = fs::read_to_string(r.path.expect("path")).expect("file");
    assert!(
        text.ends_with(
            "\n\n. en(Opravit rejstřík) @alpha :bug:\n\nvíc textu\n\n## Původní znění\n\nOpravit rejstřík\n"
        ),
        "{text}"
    );
    let bare = fx.add(Some(&llm), "Just a note").expect("bare");
    let text = fs::read_to_string(bare.path.expect("path")).expect("file");
    assert!(
        text.ends_with("# SPAI-002: Just a note\n\n- Just a note @alpha\n"),
        "{text}"
    );
}

#[test]
fn paths_in_the_report_use_forward_slashes() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx.add(Some(&llm), "Fix the index @other").expect("add");
    let path = r.path.expect("path");
    assert!(
        !path.contains('\\') && path.contains("/docs/spai/"),
        "{path}"
    );
    let again = fx.add(Some(&llm), "Fix the index").expect("duplicate");
    let dup = &again.duplicates[0].path;
    assert!(!dup.contains('\\') && dup.ends_with(".md"), "{dup}");
    let json = serde_json::to_string(&again).expect("json");
    assert!(!json.contains("\\\\"), "{json}");
}

#[test]
fn the_slug_of_a_long_title_ends_at_a_whole_word() {
    let fx = fx();
    let llm = FakeLlm::default();
    let r = fx
        .add(
            Some(&llm),
            "? A record can be blocked by another and ready lists only unblocked todos",
        )
        .expect("add");
    let name = fx.files("alpha").remove(0);
    assert_eq!(
        name,
        "2026-11-20-SPAI-001-a-record-can-be-blocked-by-another-and-ready-lists.md"
    );
    assert!(r.path.is_some_and(|p| p.ends_with(&name)));
}

#[test]
fn parallel_adds_of_one_text_write_one_record() {
    let fx = fx();
    let cwd = fx.root("alpha");
    let db_path = fx.t.path().join("central/index.db");
    let barrier = Barrier::new(2);
    let projects = &fx.projects;
    let written: Vec<bool> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                s.spawn(|| {
                    let db = Db::open(&db_path).expect("db");
                    let ctx = Ctx {
                        cwd: &cwd,
                        projects,
                        llm: None,
                        db: Some(&db),
                        limits: Thresholds::from_percent(85, 80),
                        now: NOW,
                    };
                    let input = Input {
                        text: "Fix the index",
                        project: None,
                        force: false,
                        source: None,
                        after: &[],
                    };
                    barrier.wait();
                    run(&ctx, &input).expect("add").written
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("thread"))
            .collect()
    });
    assert_eq!(written.iter().filter(|w| **w).count(), 1, "{written:?}");
    assert_eq!(fx.files("alpha").len(), 1);
}

#[test]
fn force_still_writes_a_duplicate_under_the_lock() {
    let fx = fx();
    fx.add(None, "Fix the index").expect("first");
    let forced = fx
        .add_in(
            None,
            Thresholds::from_percent(85, 80),
            &force("Fix the index"),
        )
        .expect("forced");
    assert!(forced.written && !forced.duplicates.is_empty());
    assert_eq!(fx.files("alpha").len(), 2);
}
