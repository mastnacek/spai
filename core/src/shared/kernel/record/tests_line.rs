use super::*;
use crate::shared::kernel::syntax::{parse_inline_meta, parse_spai};

fn idea() -> SpaiRecord {
    let mut r = SpaiRecord::new("SPAI-001", "Evaluate Code Mode");
    r.kind = NoteType::Idea;
    r.status = Status::Idea;
    r.tags = vec!["claude-code".into(), "code-mode".into()];
    r
}

#[test]
fn the_line_is_prefix_title_and_metadata() {
    assert_eq!(
        spai_line(&idea()),
        "? Evaluate Code Mode :claude-code:code-mode:"
    );
    let mut r = idea();
    r.status = Status::Waiting;
    r.facets.priority = Some("high".into());
    r.facets.deadline = Some("2026-12-24".into());
    r.facets.project = Some("alpha".into());
    assert_eq!(
        spai_line(&r),
        "/. Evaluate Code Mode !high @2026-12-24 @alpha :claude-code:code-mode:"
    );
    r.status = Status::Inbox;
    assert!(spai_line(&r).starts_with("# Evaluate"));
}

#[test]
fn the_line_reads_back_as_the_same_record() {
    let mut r = idea();
    r.status = Status::Working;
    r.kind = NoteType::Todo;
    r.facets.priority = Some("low".into());
    r.facets.deadline = Some("2026-12-24".into());
    r.facets.project = Some("alpha".into());
    let line = spai_line(&r);
    let parsed = parse_spai(&line, None, 2026);
    assert_eq!(
        (parsed.status, parsed.title.as_str()),
        (Status::Working, "Evaluate Code Mode")
    );
    let meta = parse_inline_meta(&line, 2026);
    assert_eq!(meta.tags, r.tags);
    assert_eq!(meta.project.as_deref(), Some("alpha"));
    assert_eq!(meta.deadline.as_deref(), Some("2026-12-24"));
    assert_eq!(meta.priority.map(|p| p.as_str()), Some("low"));
}

#[test]
fn with_spai_line_puts_it_in_front_of_the_rest() {
    let r = idea();
    assert_eq!(
        with_spai_line(&r, ""),
        "? Evaluate Code Mode :claude-code:code-mode:"
    );
    assert_eq!(
        with_spai_line(&r, "More text."),
        "? Evaluate Code Mode :claude-code:code-mode:\n\nMore text."
    );
}

#[test]
fn retarget_changes_only_the_prefix_of_the_first_line() {
    let body = "\n. Fix it !high :a:\n\n. a second line\n## Plán\n- [ ] one";
    assert_eq!(
        retarget_line(body, "x ").as_deref(),
        Some("\nx Fix it !high :a:\n\n. a second line\n## Plán\n- [ ] one")
    );
    assert_eq!(retarget_line("? Idea", "/. ").as_deref(), Some("/. Idea"));
    assert_eq!(
        retarget_line("/. Waiting\r\nrest", "# ").as_deref(),
        Some("# Waiting\r\nrest")
    );
}

#[test]
fn retarget_leaves_a_body_without_a_spai_line_alone() {
    for body in [
        "",
        "Just prose.",
        "## Plán\n- [ ] one",
        "- [ ] a step\n- [x] b",
        "x [x] odd",
    ] {
        assert_eq!(retarget_line(body, "x "), None, "{body:?}");
    }
}

#[test]
fn retitle_replaces_only_the_title_of_the_spai_line() {
    let body = "- Stary titulek !high @alpha :bug:\n\nStary titulek in notes";
    assert_eq!(
        retitle_line(body, "Stary titulek", "New title"),
        "- New title !high @alpha :bug:\n\nStary titulek in notes"
    );
    assert_eq!(retitle_line(body, "Other", "X"), body);
    assert_eq!(retitle_line("Plain text", "Plain", "X"), "Plain text");
}

#[test]
fn a_symbol_line_is_the_line_of_a_status_without_a_prefix() {
    let mut r = SpaiRecord::new("SPAI-005", "tohle je pruser");
    r.status = Status::Other("fuckup".into());
    r.symbol = "%".into();
    r.body = "\n% tohle je pruser\n\ntext".into();
    assert!(has_symbol_line(&r));
    r.body = "%tohle\n".into();
    assert!(!has_symbol_line(&r), "needs the space");
    r.body = "plain".into();
    assert!(!has_symbol_line(&r));
    r.body = "% x".into();
    r.symbol = String::new();
    assert!(!has_symbol_line(&r), "no symbol, no line");
}

#[test]
fn line_def_names_the_prefix_of_the_first_line_only_when_it_is_a_spai_line() {
    assert_eq!(line_def("\n. Todo\n\ntext").map(|d| d.symbol), Some("."));
    assert_eq!(line_def("/. Wait").map(|d| d.symbol), Some("/."));
    assert_eq!(line_def("x Done\r\n").map(|d| d.symbol), Some("x"));
    assert!(line_def("").is_none());
    assert!(line_def("Plain text\n. Todo").is_none());
    assert!(line_def("## Plán\n. Todo").is_none());
    assert!(line_def(". [ ] item").is_none());
}
