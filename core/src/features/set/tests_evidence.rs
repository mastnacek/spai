use std::fs;

use super::*;
use crate::shared::entries::testkit::{OLD, OLD_FILE, project};
use crate::shared::infra::store::testdir::TestDir;

const NOW: &str = "2026-11-20 12:00:00";

fn set(p: &Project, status: &str, evidence: Option<&str>) -> Result<Report, CmdError> {
    let ctx = Ctx {
        project: p,
        db: None,
        now: NOW,
        evidence,
        source: "coder",
    };
    run(&ctx, "SPAI-001", status)
}

#[test]
fn done_with_evidence_writes_the_key_and_a_log_entry_and_keeps_the_rest() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let r = set(&p, "done", Some("commit abc, gate green")).expect("set");
    assert!(r.changed);
    let text = fs::read_to_string(p.spai_dir.join(OLD_FILE)).expect("file");
    let expected = OLD
        .replace("status: todo", "status: done")
        .replace("spai_symbol: '.'", "spai_symbol: 'x'")
        .replace("\n. Old one", "\nx Old one")
        .replace(
            "notes_unid: ABC123\n",
            "notes_unid: ABC123\ndone_evidence: \"commit abc, gate green\"\n",
        )
        + "\n## Log\n- 2026-11-20 12:00 (coder) done: commit abc, gate green\n";
    assert_eq!(text, expected);
}

#[test]
fn evidence_with_another_status_is_usage_and_writes_nothing() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    for status in ["working", "todo", "cancelled"] {
        assert_eq!(set(&p, status, Some("x")).expect_err(status).code(), 2);
    }
    assert_eq!(set(&p, "done", Some("  ")).expect_err("empty").code(), 2);
    assert_eq!(
        fs::read_to_string(p.spai_dir.join(OLD_FILE)).expect("file"),
        OLD
    );
}

#[test]
fn evidence_on_a_record_that_is_already_done_is_still_recorded() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    set(&p, "done", None).expect("done");
    let r = set(&p, "done", Some("later proof")).expect("evidence");
    assert!(r.changed);
    let text = fs::read_to_string(p.spai_dir.join(OLD_FILE)).expect("file");
    assert!(text.contains("done_evidence: \"later proof\""), "{text}");
    assert!(!set(&p, "done", None).expect("again").changed);
}
