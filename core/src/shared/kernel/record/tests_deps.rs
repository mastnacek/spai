//! `blocked_by` in the frontmatter: read, written, and unknown keys kept around it.

use super::*;

const WITH_BLOCKERS: &str = "---\ntype: Todo\ntitle: \"A\"\ntimestamp: 2026-11-20 10:00:00\nstatus: todo\nspai_symbol: '.'\nblocked_by: [SPAI-003, SPAI-004]\narea: Notes\n---\n\n# SPAI-005: A\n\n. A\n";

#[test]
fn inline_list_roundtrips_and_unknown_keys_stay() {
    let r = parse_markdown(WITH_BLOCKERS);
    assert_eq!(r.blocked_by, ["SPAI-003", "SPAI-004"]);
    assert_eq!(r.extra, ["area: Notes"]);
    assert_eq!(format_markdown(&r), WITH_BLOCKERS);
}

#[test]
fn block_list_is_read_and_written_inline() {
    let text = WITH_BLOCKERS.replace(
        "blocked_by: [SPAI-003, SPAI-004]",
        "blocked_by:\n  - SPAI-003\n- 'SPAI-004'",
    );
    let r = parse_markdown(&text);
    assert_eq!(r.blocked_by, ["SPAI-003", "SPAI-004"]);
    assert_eq!(r.extra, ["area: Notes"]);
    assert_eq!(format_markdown(&r), WITH_BLOCKERS);
}

#[test]
fn no_blockers_no_key() {
    let mut r = parse_markdown(WITH_BLOCKERS);
    r.blocked_by.clear();
    assert!(!format_markdown(&r).contains("blocked_by"));
}
