//! Port of `formatSpaiMarkdown and parseSpaiMarkdown roundtrip` (storage.test.ts)
//! plus the exact on-disk layout.

use super::*;
use crate::shared::kernel::model::{NoteType, Status};

fn sample() -> SpaiRecord {
    let mut r = SpaiRecord::new("SPAI-001", "Implementovat modul");
    r.kind = NoteType::Todo;
    r.status = Status::Todo;
    r.symbol = ".".into();
    r.timestamp = "2026-08-27 10:50:45".into();
    r.source = Some("pi-spai".into());
    r.tags = vec!["core".into(), "dev".into()];
    r.facets.priority = Some("high".into());
    r.facets.deadline = Some("2026-09-01".into());
    r.facets.project = Some("pi-spai".into());
    r.body = ". Implementovat modul podle specifikace".into();
    r
}

const SAMPLE_MD: &str = "\
---
type: Todo
title: \"Implementovat modul\"
timestamp: 2026-08-27 10:50:45
status: todo
source: pi-spai
tags: [core, dev]
facets:
  priority: high
  deadline: 2026-09-01
  project: pi-spai
spai_symbol: '.'
---

# SPAI-001: Implementovat modul

. Implementovat modul podle specifikace
";

#[test]
fn format_matches_pi_spai_layout() {
    assert_eq!(format_markdown(&sample()), SAMPLE_MD);
}

#[test]
fn parse_then_format_roundtrips_text() {
    let parsed = parse_markdown(SAMPLE_MD);
    assert_eq!(parsed, sample());
    assert_eq!(format_markdown(&parsed), SAMPLE_MD);
}

#[test]
fn roundtrip_record_fields() {
    let r = sample();
    let parsed = parse_markdown(&format_markdown(&r));
    assert_eq!(parsed.id, "SPAI-001");
    assert_eq!(parsed.title, "Implementovat modul");
    assert_eq!(parsed.kind, NoteType::Todo);
    assert_eq!(parsed.status, Status::Todo);
    assert_eq!(parsed.facets.priority.as_deref(), Some("high"));
    assert_eq!(parsed.facets.deadline.as_deref(), Some("2026-09-01"));
}

#[test]
fn crlf_files_are_written_back_with_crlf() {
    let crlf = SAMPLE_MD.replace('\n', "\r\n");
    let parsed = parse_markdown(&crlf);
    assert!(parsed.crlf);
    assert_eq!(parsed.body, ". Implementovat modul podle specifikace");
    assert_eq!(format_markdown(&parsed), crlf);
}

#[test]
fn inbox_symbol_is_omitted_and_facets_block_too() {
    let mut r = SpaiRecord::new("SPAI-002", "Inbox item");
    r.kind = NoteType::Note;
    r.status = Status::Inbox;
    r.timestamp = "2026-10-01 08:00:00".into();
    r.source = Some("pi-spai".into());
    r.body = "# Inbox item".into();
    let md = format_markdown(&r);
    assert!(!md.contains("spai_symbol"));
    assert!(!md.contains("facets"));
    assert!(!md.contains("tags"));
    assert_eq!(parse_markdown(&md), r);
}

#[test]
fn title_with_quotes_and_backslash_roundtrips() {
    let mut r = sample();
    r.title = "Fix \"quoted\" path C:\\tmp\\x".into();
    let md = format_markdown(&r);
    assert!(md.contains(r#"title: "Fix \"quoted\" path C:\\tmp\\x""#));
    assert_eq!(parse_markdown(&md).title, r.title);
}

#[test]
fn new_keys_lang_title_cs_pending() {
    let mut r = sample();
    r.lang = Some("en".into());
    r.title_cs = Some("Implementovat \"modul\"".into());
    r.pending = vec!["translate".into(), "embed".into()];
    let md = format_markdown(&r);
    assert!(md.contains("spai_symbol: '.'\nlang: en\ntitle_cs: \"Implementovat \\\"modul\\\"\"\npending: [translate, embed]\n---"));
    let parsed = parse_markdown(&md);
    assert_eq!(parsed, r);
    assert_eq!(format_markdown(&parsed), md);
}

#[test]
fn body_keeps_inner_blank_lines_and_trailing_text_is_trimmed() {
    let mut r = sample();
    r.body = "x první\n\n## Plán\n- [ ] a\n\n\nposlední".into();
    let md = format_markdown(&r);
    assert_eq!(parse_markdown(&md).body, r.body);
    let padded = md.replace("poslední\n", "poslední\n\n\n");
    assert_eq!(parse_markdown(&padded).body, r.body);
}

#[test]
fn header_without_id_and_header_with_colon_title() {
    let md = "---\ntype: Note\n---\n\n# Fix: this thing\n\ntext\n";
    let r = parse_markdown(md);
    assert_eq!((r.id.as_str(), r.title.as_str()), ("", "Fix: this thing"));
    assert_eq!(r.body, "text");
    let md = "---\ntype: Note\n---\n\n# SPAI-012: Real: title\n";
    let r = parse_markdown(md);
    assert_eq!(
        (r.id.as_str(), r.title.as_str()),
        ("SPAI-012", "Real: title")
    );
}
