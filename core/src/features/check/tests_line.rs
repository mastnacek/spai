//! The SPAI line: a sidebar status owns its line, a missing one is built from
//! the title, the heading or the file name, and when it cannot be the finding says why.

use super::tests::{clean, found, fx};
use super::*;

const FRONT: &str =
    "---\ntype: Todo\nstatus: todo\nspai_symbol: '.'\ntimestamp: 2026-11-11 10:00:00\n---\n";

fn only(r: &Report, code: &str) -> Vec<Finding> {
    r.findings
        .iter()
        .filter(|f| f.code == code)
        .cloned()
        .collect()
}

#[test]
fn a_sidebar_status_with_its_symbol_line_has_no_missing_line() {
    let f = fx(&clean());
    let file = "2026-10-05-SPAI-005-tohle-je-pruser.md";
    f.write(
        file,
        "---\ntype: Note\ntitle: \"tohle je pruser\"\ntimestamp: 2026-10-05 13:20:20\nstatus: fuckup\nspai_symbol: '%'\n---\n\n# SPAI-005: tohle je pruser\n\n% tohle je pruser\n",
    );
    f.reindex();
    let r = f.check(false);
    assert_eq!(found(&r), [("status-unknown", file)]);
}

#[test]
fn an_unknown_status_without_any_line_is_reported_with_the_reason_and_left_alone() {
    let f = fx(&clean());
    let file = "2026-10-05-SPAI-005-x.md";
    let text = "---\ntype: Note\ntitle: \"x\"\ntimestamp: 2026-10-05 13:20:20\nstatus: fuckup\nspai_symbol: '%'\n---\n\n# SPAI-005: x\n\nplain text\n";
    f.write(file, text);
    f.reindex();
    let r = f.check(true);
    let missing = only(&r, "spai-line-missing");
    assert_eq!(missing.len(), 1, "{:?}", found(&r));
    assert_eq!(missing[0].fix, None);
    assert!(missing[0].message.contains("fuckup") && missing[0].message.contains("nesestaví"));
    assert_eq!(f.read(file), text, "the file is not touched");
}

#[test]
fn the_line_is_built_from_the_heading_when_the_title_key_is_missing() {
    let f = fx(&clean());
    let file = "2026-11-14-SPAI-004-from-name.md";
    f.write(
        file,
        &format!("{FRONT}\n# SPAI-004: Heading title\n\nbody\n"),
    );
    f.reindex();
    let r = f.check(true);
    assert!(
        r.fixed.iter().any(|x| x.code == "spai-line-missing"),
        "{:?}",
        found(&r)
    );
    let text = f.read(file);
    assert!(text.contains("\n. Heading title\n\nbody"), "{text}");
    assert_eq!(found(&r), []);
}

#[test]
fn the_line_is_built_from_the_file_name_when_there_is_no_title_and_no_heading() {
    let f = fx(&clean());
    let file = "2026-11-14-SPAI-004-from-the-slug.md";
    f.write(file, &format!("{FRONT}\nbody only\n"));
    f.reindex();
    let r = f.check(true);
    assert!(
        r.fixed.iter().any(|x| x.code == "spai-line-missing"),
        "{:?}",
        found(&r)
    );
    let text = f.read(file);
    assert!(text.contains("\n. from the slug\n\nbody only"), "{text}");
    assert!(text.contains("title: \"from the slug\""), "{text}");
}

#[test]
fn without_title_heading_or_slug_the_finding_says_why_and_nothing_is_written() {
    let f = fx(&clean());
    let file = "2026-11-14-SPAI-004.md";
    let text = format!("{FRONT}\nbody only\n");
    f.write(file, &text);
    f.reindex();
    let r = f.check(true);
    let missing = only(&r, "spai-line-missing");
    assert_eq!(missing.len(), 1, "{:?}", found(&r));
    assert_eq!(missing[0].fix, None);
    assert!(
        missing[0]
            .message
            .contains("chybí titulek, nadpis i název souboru")
    );
    assert_eq!(f.read(file), text);
}
