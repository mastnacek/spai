use std::fs;

use super::*;
use crate::shared::entries::testkit::{OLD, OLD_FILE, project};
use crate::shared::infra::store::testdir::TestDir;

const NOW: &str = "2026-11-20 12:00:00";

fn log_it(p: &Project, id: &str, text: &str) -> Result<Report, CmdError> {
    let ctx = Ctx {
        project: p,
        db: None,
        now: NOW,
        source: "coder",
    };
    run(&ctx, id, text)
}

fn file(p: &Project) -> String {
    fs::read_to_string(p.spai_dir.join(OLD_FILE)).expect("file")
}

#[test]
fn creates_the_section_once_and_appends_in_order_keeping_the_rest() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let r = log_it(&p, "SPAI-001", "first").expect("log");
    assert_eq!(r.logged.text, "first");
    log_it(&p, "1", "second").expect("log");
    let text = file(&p);
    assert_eq!(text.matches("## Log").count(), 1);
    let expected = OLD.to_string()
        + "\n## Log\n- 2026-11-20 12:00 (coder) first\n- 2026-11-20 12:00 (coder) second\n";
    assert_eq!(text, expected, "unknown keys, plan and SPAI line stay");
    assert!(text.contains("area: Notes\nnotes_unid: ABC123"));
}

#[test]
fn multi_line_text_is_indented_under_the_entry() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    log_it(&p, "1", "line one\nline two").expect("log");
    assert!(
        file(&p).ends_with("(coder) line one\n  line two\n"),
        "{}",
        file(&p)
    );
}

#[test]
fn bad_input_changes_nothing() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    assert_eq!(log_it(&p, "9", "x").expect_err("unknown").code(), 1);
    assert_eq!(log_it(&p, "x1", "x").expect_err("bad id").code(), 2);
    assert_eq!(log_it(&p, "1", "  ").expect_err("empty").code(), 2);
    assert_eq!(file(&p), OLD);
}
