//! Port of `status-preserve.test.ts` (foreign frontmatter survives) and the
//! tolerance cases of the parser.

use super::*;
use crate::shared::kernel::model::{NoteType, Status};

/// Same shape as a task written by the Lotus Notes export (ExportSpaiTasks.lss).
fn notes_task() -> String {
    [
        "---",
        "type: Todo",
        "title: \"[ZOP-1] Testovací databáze: něco nefunguje\"",
        "timestamp: 2026-10-30 08:03:02",
        "status: todo",
        "source: lotus-notes-test",
        "tags: [domino, notes]",
        "facets:",
        "  priority: low",
        "  deadline: 2018-03-31",
        "  project: proj",
        "  database_path: D:/x/databaze/data__Test",
        "  notes_unid: 0123456789ABCDEF0123456789ABCDEF",
        "  notes_form: ZOP",
        "spai_symbol: '.'",
        "---",
        "",
        "# SPAI-001: [ZOP-1] Testovací databáze: něco nefunguje",
        "",
        ". [ZOP-1] Testovací databáze: něco nefunguje @proj !low :domino:",
        "",
        "### Popis požadavku",
        "text",
        "",
    ]
    .join("\r\n")
}

#[test]
fn notes_export_is_read_and_written_back_unchanged() {
    let text = notes_task();
    let r = parse_markdown(&text);
    assert_eq!(r.source.as_deref(), Some("lotus-notes-test"));
    assert_eq!(
        r.facets.extra_value("database_path"),
        Some("D:/x/databaze/data__Test")
    );
    assert_eq!(
        r.facets.extra_value("notes_unid"),
        Some("0123456789ABCDEF0123456789ABCDEF")
    );
    assert_eq!(r.facets.extra_value("notes_form"), Some("ZOP"));
    assert_eq!(format_markdown(&r), text);
}

#[test]
fn status_change_keeps_foreign_keys() {
    let mut r = parse_markdown(&notes_task());
    r.status = Status::Waiting;
    r.symbol = "/.".into();
    r.body = r.body.replacen(". [ZOP-1]", "/. [ZOP-1]", 1);
    let after = format_markdown(&r);

    assert!(after.contains("notes_unid: 0123456789ABCDEF0123456789ABCDEF"));
    assert!(after.contains("database_path: D:/x/databaze/data__Test"));
    assert!(after.contains("source: lotus-notes-test"));
    assert!(after.contains("\r\nstatus: waiting\r\n"));
    assert!(after.contains("\r\nspai_symbol: '/.'\r\n"));
    assert!(after.contains("\r\n/. [ZOP-1]"));
    assert!(after.contains("### Popis požadavku"));
    assert_eq!(after.matches("status:").count(), 1);
    assert!(
        !after.replace("\r\n", "").contains('\n'),
        "line ends stay CRLF"
    );
}

#[test]
fn unknown_top_level_keys_keep_order_and_blocks() {
    let md = "\
---
type: Idea
title: \"T\"
timestamp: 2026-01-01 00:00:00
status: idea
zeta: 1
alpha:
  nested: x
  more: y
list:
- a
- b
omega: 'q'
---

# SPAI-003: T

? T
";
    let r = parse_markdown(md);
    assert_eq!(r.kind, NoteType::Idea);
    assert_eq!(r.extra_value("zeta"), Some("1"));
    assert_eq!(r.extra_value("omega"), Some("'q'"));
    assert_eq!(r.extra.len(), 8);
    assert_eq!(format_markdown(&r), md);
}

#[test]
fn unknown_status_and_type_survive() {
    let md =
        "---\ntype: Mood\ntitle: \"x\"\ntimestamp: t\nstatus: win\n---\n\n# SPAI-004: x\n\nbody\n";
    let r = parse_markdown(md);
    assert_eq!(r.kind, NoteType::Other("Mood".into()));
    assert_eq!(r.status, Status::Other("win".into()));
    assert_eq!(format_markdown(&r), md);
}

#[test]
fn tags_accept_list_forms() {
    let md = "---\ntags: [a, \"b\", 'c', ]\n---\n";
    assert_eq!(parse_markdown(md).tags, ["a", "b", "c"]);
    let md = "---\ntags:\n  - x\n  - \"y\"\nstatus: todo\n---\n";
    let r = parse_markdown(md);
    assert_eq!(r.tags, ["x", "y"]);
    assert_eq!(r.status, Status::Todo);
    assert_eq!(parse_markdown("---\ntags: solo\n---\n").tags, ["solo"]);
}

#[test]
fn missing_or_broken_frontmatter_is_tolerated() {
    let r = parse_markdown("# SPAI-009: Jen hlavička\n\ntělo\n");
    assert_eq!(
        (r.id.as_str(), r.title.as_str(), r.body.as_str()),
        ("SPAI-009", "Jen hlavička", "tělo")
    );

    let unterminated = "---\ntype: Todo\n# SPAI-010: x\n";
    let r = parse_markdown(unterminated);
    assert_eq!(r.id, "");
    assert!(r.body.contains("type: Todo"));

    let r = parse_markdown("");
    assert_eq!(
        (r.id.as_str(), r.title.as_str(), r.body.as_str()),
        ("", "", "")
    );
    let r = parse_markdown("---\n---\n");
    assert_eq!(r.body, "");
}

#[test]
fn dashes_inside_values_do_not_end_the_frontmatter() {
    let md = "---\ntype: Todo\ntitle: \"a\n----\nstatus: done\n---\n\n# SPAI-001: a\n\nb\n";
    let r = parse_markdown(md);
    assert_eq!(r.status, Status::Done);
    assert_eq!(r.id, "SPAI-001");
}

#[test]
fn double_hash_first_line_is_body_not_header() {
    let r = parse_markdown("---\ntype: Note\n---\n\n## Plán\n- [ ] a\n");
    assert_eq!(r.id, "");
    assert_eq!(r.body, "## Plán\n- [ ] a");
}
