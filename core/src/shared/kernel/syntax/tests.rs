//! Ports of `test/spai.test.ts` (prefixes, tags, plan) plus the degenerate
//! inputs of `syntax.md`.

use super::*;
use crate::shared::kernel::model::{NoteType, Status};

fn parsed(text: &str) -> ParsedSpai {
    parse_spai(text, None, 2026)
}

#[test]
fn match_prefix_parses_standard_table() {
    let cases = [
        (". Úkol pro release", Status::Todo, NoteType::Todo),
        ("/ Rozpracováno", Status::Working, NoteType::Todo),
        ("/. Čeká na review", Status::Waiting, NoteType::Todo),
        ("x Hotovo", Status::Done, NoteType::Todo),
        ("X Hotovo", Status::Done, NoteType::Todo),
        ("z Zrušeno", Status::Cancelled, NoteType::Todo),
        ("Z Zrušeno", Status::Cancelled, NoteType::Todo),
        ("? Nový nápad", Status::Idea, NoteType::Idea),
        ("- Poznámka o architektuře", Status::Note, NoteType::Note),
        ("# Inbox", Status::Inbox, NoteType::Note),
    ];
    for (line, status, kind) in cases {
        let def = match_prefix(line).unwrap_or_else(|| panic!("no prefix for {line}"));
        assert_eq!(def.status, status, "{line}");
        assert_eq!(def.note_type, kind, "{line}");
    }
    assert_eq!(match_prefix("bez prefixu"), None);
    assert_eq!(match_prefix("."), None, "prefix needs the trailing space");
}

#[test]
fn prefix_table_has_ten_rows_and_symbols() {
    assert_eq!(PREFIXES.len(), 10);
    assert_eq!(match_prefix("/. a").map(|d| d.symbol), Some("/."));
    assert_eq!(match_prefix("X a").map(|d| d.symbol), Some("x"));
    assert_eq!(match_prefix("Z a").map(|d| d.symbol), Some("z"));
    assert_eq!(match_prefix("# a").map(|d| d.symbol), Some(""));
}

#[test]
fn waiting_prefix_wins_over_working() {
    // `/. ` must be tested before `/ `, and "/ ." is a working item.
    assert_eq!(
        match_prefix("/. x").map(|d| d.status.clone()),
        Some(Status::Waiting)
    );
    assert_eq!(
        match_prefix("/ .x").map(|d| d.status.clone()),
        Some(Status::Working)
    );
}

#[test]
fn strip_prefix_removes_leading_prefix() {
    assert_eq!(strip_prefix(". Test"), "Test");
    assert_eq!(strip_prefix("x Done"), "Done");
    assert_eq!(strip_prefix("/. Wait"), "Wait");
    assert_eq!(strip_prefix("plain"), "plain");
}

#[test]
fn tags_chained_blocks() {
    let (tags, clean) = extract_tags("Oprava IPC :ipc:bug:windows:");
    assert_eq!(tags, ["ipc", "bug", "windows"]);
    assert_eq!(clean, "Oprava IPC");
}

#[test]
fn tags_whitespace_separated_blocks_none_dropped() {
    let (tags, clean) = extract_tags("Posílat jen těm, kdož mají okruh :bl: :email: :okruhy:");
    assert_eq!(tags, ["bl", "email", "okruhy"]);
    assert_eq!(clean, "Posílat jen těm, kdož mají okruh");
}

#[test]
fn tags_ignore_glued_hashtag_and_unterminated() {
    assert!(extract_tags("slovo:bug:").0.is_empty());
    assert!(extract_tags("text #bug").0.is_empty());
    assert!(extract_tags("text bug:").0.is_empty());
    assert!(extract_tags("text :bug").0.is_empty());
    assert!(extract_tags("text :a::b:").0.is_empty());
    assert!(
        extract_tags("text :ěš:").0.is_empty(),
        "no diacritics in tags"
    );
}

#[test]
fn tags_deduplicate_and_start_of_text() {
    assert_eq!(extract_tags(":a:b: x :a:").0, ["a", "b"]);
    assert_eq!(extract_tags(":api/v1:x.y_z-w:").0, ["api/v1", "x.y_z-w"]);
}

#[test]
fn subtasks_read_only_the_plan_section() {
    let body = "\
. [ZOP-342] Hlavní úkol @proj

Přeposlaná pošta z Notes:
x tohle není krok
- [ ] ani tohle

## Plán
- [ ] Krok 1
- [x] Krok 2
  - [X] Krok 3
. starý prefix se nepočítá

## Návrh řešení
- [ ] mimo plán
";
    let steps: Vec<(String, bool)> = parse_subtasks(body)
        .into_iter()
        .map(|s| (s.text, s.done))
        .collect();
    assert_eq!(
        steps,
        [
            ("Krok 1".into(), false),
            ("Krok 2".into(), true),
            ("Krok 3".into(), true)
        ]
    );
    assert_eq!(parse_subtasks("## Kroky\n- [ ] a").len(), 1);
    assert_eq!(parse_subtasks("## plan\n* [x] a").len(), 1);
    assert_eq!(parse_subtasks("## Planeta\n- [ ] a").len(), 0);
    assert_eq!(parse_subtasks("## PLÁN\r\n- [ ] a\r\n")[0].text, "a");
    assert_eq!(parse_subtasks("## Plán\n- [ ]\n- [ ]x\n-[ ] y").len(), 0);
}

#[test]
fn subtask_line_index_and_progress() {
    let s = parse_subtasks("x\n## Plán\n- [ ] a\n- [x] b\n- [x] c");
    assert_eq!(
        s.iter().map(|t| t.line_index).collect::<Vec<_>>(),
        [2, 3, 4]
    );
    assert_eq!(progress(&s), (2, 3));
    assert_eq!(progress(&[]), (0, 0));
}

#[test]
fn parse_spai_title_type_status() {
    let p = parsed(". Implementovat SPAI ledger :dev:");
    assert_eq!(p.note_type, NoteType::Todo);
    assert_eq!(p.status, Status::Todo);
    assert_eq!(p.symbol, ".");
    assert_eq!(p.title, "Implementovat SPAI ledger");
    assert_eq!(p.first_line_index, Some(0));
}

#[test]
fn parse_spai_skips_leading_blank_lines() {
    let p = parsed("\n  \n/ Rozpracováno\nvíc");
    assert_eq!(p.status, Status::Working);
    assert_eq!(p.title, "Rozpracováno");
    assert_eq!(p.first_line_index, Some(2));
}

#[test]
fn parse_spai_tolerates_leading_metadata() {
    let p = parsed("@pi-spai . Fix bug");
    assert_eq!(p.note_type, NoteType::Todo);
    assert_eq!(p.status, Status::Todo);
    assert_eq!(p.title, "Fix bug");
}

#[test]
fn parse_spai_without_prefix_falls_back() {
    let p = parsed("Jen text");
    assert_eq!(
        (p.note_type, p.status, p.symbol.as_str()),
        (NoteType::Note, Status::Note, "")
    );
    assert_eq!(p.title, "Jen text");
    let manual = parse_spai("Jen text", Some(NoteType::Todo), 2026);
    assert_eq!(
        (manual.note_type, manual.status),
        (NoteType::Todo, Status::Todo)
    );
}

#[test]
fn parse_spai_empty_and_degenerate() {
    for text in ["", "   ", "\n\n \t\n"] {
        let p = parsed(text);
        assert_eq!(p.title, EMPTY_NOTE_TITLE);
        assert_eq!(p.status, Status::Inbox);
        assert_eq!(p.first_line_index, None);
    }
    assert_eq!(parsed(". @proj !high :a:").title, NEW_ITEM_TITLE);
    assert_eq!(parsed(".").title, ".");
}

#[test]
fn parse_spai_heading_becomes_inbox_note() {
    let p = parsed("# Something");
    assert_eq!(p.title, "Something");
    assert_eq!(p.status, Status::Inbox);
    assert_eq!(p.symbol, "");
    assert_eq!(p.note_type, NoteType::Note);
}
