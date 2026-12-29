use super::*;

const NOW: &str = "2026-11-20 12:34:56";

#[test]
fn first_entry_creates_the_section_once_at_the_end() {
    let body = ". Title\n\n## Plán\n- [ ] one";
    let one = append(body, NOW, "coder", "started");
    assert_eq!(
        one,
        ". Title\n\n## Plán\n- [ ] one\n\n## Log\n- 2026-11-20 12:34 (coder) started"
    );
    let two = append(&one, "2026-11-20 13:00:01", "tester", "checked");
    assert_eq!(two.matches("## Log").count(), 1);
    assert!(
        two.ends_with("(coder) started\n- 2026-11-20 13:00 (tester) checked"),
        "{two}"
    );
}

#[test]
fn empty_body_starts_with_the_heading() {
    assert_eq!(
        append("", NOW, "", "x"),
        "## Log\n- 2026-11-20 12:34 (spai) x"
    );
}

#[test]
fn entry_goes_to_the_end_of_the_log_even_before_a_later_section() {
    let body = "## Log\n- 2026-11-20 10:00 (a) one\n\n## After\ntext";
    let out = append(body, NOW, "b", "two");
    assert_eq!(
        out,
        "## Log\n- 2026-11-20 10:00 (a) one\n- 2026-11-20 12:34 (b) two\n\n## After\ntext"
    );
}

#[test]
fn multi_line_text_is_indented_and_parsed_back() {
    let out = append("x", NOW, "coder", "first\nsecond\n\nthird");
    assert!(out.ends_with("(coder) first\n  second\n\n  third"), "{out}");
    let out = append(&out, NOW, "coder", "next");
    let entries = parse(&out);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].text, "first\nsecond\n\nthird");
    assert_eq!(
        (
            entries[1].time.as_str(),
            entries[1].source.as_str(),
            entries[1].text.as_str()
        ),
        ("2026-11-20 12:34", "coder", "next")
    );
}

#[test]
fn parse_ignores_everything_outside_the_section() {
    let body = "- 2026-11-20 10:00 (a) not log\n\n## Log\nprose\n- 2026-11-20 10:00 (a) one\n\n## After\n- 2026-11-20 10:00 (a) not log";
    let e = parse(body);
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].text, "one");
    assert!(parse("no section").is_empty());
}

#[test]
fn source_is_kept_on_one_line_without_a_closing_bracket() {
    let out = append("", NOW, "a) b\nc", "x");
    assert_eq!(parse(&out)[0].source, "a b c");
}

#[test]
fn evidence_key_is_set_replaced_and_read_back() {
    let mut extra = vec!["area: Notes".to_string()];
    set_evidence(&mut extra, "commit abc \"gate\" \\ ok\nline2");
    assert_eq!(extra.len(), 2);
    assert_eq!(
        evidence(&extra).as_deref(),
        Some("commit abc \"gate\" \\ ok line2")
    );
    set_evidence(&mut extra, "second");
    assert_eq!(
        extra,
        vec![
            "area: Notes".to_string(),
            "done_evidence: \"second\"".to_string()
        ]
    );
    assert_eq!(evidence(&[]), None);
}
