use super::*;

const BODY: &str = ". Ship it @api\n\nIntro text,\nsecond line.\n\n## Plán\n- [x] done one\n- [ ] open two\n  continued here\n1. numbered\n> quoted\n\n```rust\nfn main() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n---\n\n## Log\n- 2026-11-20 10:00 (spai) logged text\n\n## Původní znění\n\n. Dodat věc";

#[test]
fn parts_split_the_spai_line_the_text_and_the_verbatim_sections() {
    let p = partition(BODY);
    assert_eq!(p.first.as_deref(), Some(". Ship it @api"));
    assert!(p.text.starts_with("Intro text,"), "{}", p.text);
    assert!(p.text.ends_with("---"), "{}", p.text);
    assert!(
        !p.text.contains("Log") && !p.text.contains("Dodat"),
        "{}",
        p.text
    );
    assert_eq!(
        p.tail,
        "## Log\n- 2026-11-20 10:00 (spai) logged text\n\n## Původní znění\n\n. Dodat věc"
    );
}

#[test]
fn log_text_does_not_change_the_translated_part() {
    let a = partition(BODY);
    let b = partition(&BODY.replace("logged text", "another entry"));
    assert_eq!(a.text, b.text);
    assert_ne!(a.tail, b.tail);
}

#[test]
fn a_body_without_a_spai_line_is_all_text_and_a_fenced_heading_is_not_a_section() {
    let p = partition("Plain start\n\n```\n## Log\n```\n\nmore");
    assert_eq!(p.first, None);
    assert!(p.text.contains("## Log") && p.tail.is_empty(), "{p:?}");
}

#[test]
fn units_keep_markers_exactly_and_text_is_split_from_them() {
    let units = split(&partition(BODY).text);
    let text: Vec<(&str, &str)> = units
        .iter()
        .filter_map(|u| match u {
            Unit::Text { prefix, text } => Some((prefix.as_str(), text.as_str())),
            Unit::Keep(_) => None,
        })
        .collect();
    assert_eq!(
        text,
        [
            ("", "Intro text,\nsecond line."),
            ("## ", "Plán"),
            ("- [x] ", "done one"),
            ("- [ ] ", "open two"),
            ("  ", "continued here"),
            ("1. ", "numbered"),
            ("> ", "quoted"),
        ]
    );
    assert_eq!(text_units(&units), 7);
}

#[test]
fn code_tables_blank_lines_and_rules_are_kept_whole() {
    let units = split(&partition(BODY).text);
    for line in [
        "```rust",
        "fn main() {}",
        "```",
        "| a | b |",
        "|---|---|",
        "| 1 | 2 |",
        "---",
        "",
    ] {
        assert!(units.contains(&Unit::Keep(line.to_string())), "{line:?}");
    }
}

#[test]
fn an_empty_checkbox_and_a_number_only_line_are_not_text() {
    let units = split("- [ ] \n12 34\n");
    assert_eq!(text_units(&units), 0);
}
