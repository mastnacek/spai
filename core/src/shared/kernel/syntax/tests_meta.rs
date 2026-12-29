//! Ports of `test/spai.test.ts` (priority, deadline, project, inline meta).

use super::*;
use crate::shared::kernel::model::Priority;

#[test]
fn priority_bare_and_named() {
    let (p, clean) = extract_priority("! . Důležitý úkol");
    assert_eq!(p, Some(Priority::High));
    assert_eq!(clean, ". Důležitý úkol");
    assert_eq!(extract_priority("a !low").0, Some(Priority::Low));
    assert_eq!(extract_priority("a !MEDIUM b").0, Some(Priority::Medium));
    assert_eq!(extract_priority("a !High").0, Some(Priority::High));
}

#[test]
fn priority_non_matches_stay_literal() {
    for text in ["a !urgent", "a !!!", "a!", "a !highx", "a !!"] {
        let (p, clean) = extract_priority(text);
        assert_eq!(p, None, "{text}");
        assert_eq!(clean, text);
    }
}

#[test]
fn priority_only_first_match_is_consumed() {
    let (p, clean) = extract_priority("a !low b !high");
    assert_eq!(p, Some(Priority::Low));
    assert_eq!(clean, "a b !high");
}

#[test]
fn deadline_iso_and_dotted() {
    let (d, clean) = extract_deadline(". Dokončit @2026-09-15", 2030);
    assert_eq!(d.as_deref(), Some("2026-09-15"));
    assert_eq!(clean, ". Dokončit");
    assert_eq!(
        extract_deadline(". Odeslat @15.09.", 2026).0.as_deref(),
        Some("2026-09-15")
    );
    assert_eq!(
        extract_deadline("x @5.9. y", 2026).0.as_deref(),
        Some("2026-09-05")
    );
    assert_eq!(
        extract_deadline("x @5.9.2027", 2026).0.as_deref(),
        Some("2027-09-05")
    );
}

#[test]
fn deadline_dotted_year_comes_from_parameter() {
    assert_eq!(
        extract_deadline("@15.09.", 2026).0.as_deref(),
        Some("2026-09-15")
    );
    assert_eq!(
        extract_deadline("@15.09.", 2031).0.as_deref(),
        Some("2031-09-15")
    );
}

#[test]
fn deadline_requires_trailing_dot_and_boundary() {
    for text in [
        "@15.9",
        "@15.09.20",
        "@2026-09-1",
        "a@2026-09-15",
        "@2026-09-15x",
    ] {
        assert_eq!(extract_deadline(text, 2026).0, None, "{text}");
    }
}

#[test]
fn project_name_quoted_and_paths() {
    let (p, clean) = extract_project(". Dokončit task @herdr :feature:");
    assert_eq!(p.as_deref(), Some("herdr"));
    assert_eq!(clean, ". Dokončit task :feature:");

    let (p, clean) = extract_project(". Task @\"my awesome project\" !high");
    assert_eq!(p.as_deref(), Some("my awesome project"));
    assert_eq!(clean, ". Task !high");

    let (p, clean) = extract_project(". Task @D:/projects/pi/plugins/pi-spai/ :test:");
    assert_eq!(p.as_deref().map(project_leaf), Some("pi-spai"));
    assert_eq!(clean, ". Task :test:");

    let (p, clean) = extract_project(". Task @\"D:/projects/pi/plugins/pi-spai/\" !high");
    assert_eq!(p.as_deref().map(project_leaf), Some("pi-spai"));
    assert_eq!(clean, ". Task !high");

    let (p, _) = extract_project("a @D:\\work\\proj\\ b");
    assert_eq!(p.as_deref().map(project_leaf), Some("proj"));
}

#[test]
fn project_ignores_dates_and_needs_quotes_for_diacritics() {
    let (p, clean) = extract_project(". Task @2026-09-01");
    assert_eq!(p, None);
    assert_eq!(clean, ". Task @2026-09-01");
    assert_eq!(extract_project("a @01.09. b").0, None);
    assert_eq!(extract_project("a @projekt-é b").0, None);
    assert_eq!(
        extract_project("a @\"projekt é\" b").0.as_deref(),
        Some("projekt é")
    );
    assert_eq!(extract_project("a@proj").0, None);
}

#[test]
fn project_leaf_variants() {
    assert_eq!(project_leaf("pi-spai"), "pi-spai");
    assert_eq!(project_leaf("D:/a/b/"), "b");
    assert_eq!(project_leaf("D:\\a\\b"), "b");
}

#[test]
fn inline_meta_extracts_everything() {
    let m = parse_inline_meta("! . Opravit chybu @pi-spai @2026-09-01 :urgent:core:", 2026);
    assert_eq!(m.priority, Some(Priority::High));
    assert_eq!(m.deadline.as_deref(), Some("2026-09-01"));
    assert_eq!(m.project.as_deref(), Some("pi-spai"));
    assert_eq!(m.tags, ["urgent", "core"]);
    assert_eq!(m.clean_body, ". Opravit chybu");
}

#[test]
fn inline_meta_deadline_before_project_even_when_date_comes_first() {
    // Code order (priority, deadline, project, tags) — not the order in syntax.md.
    let m = parse_inline_meta("a @2026-09-01 @proj", 2026);
    assert_eq!(m.deadline.as_deref(), Some("2026-09-01"));
    assert_eq!(m.project.as_deref(), Some("proj"));
    assert_eq!(m.clean_body, "a");
}

#[test]
fn inline_meta_plain_text_and_whitespace() {
    let m = parse_inline_meta("  nic   zvláštního\t\n", 2026);
    assert_eq!(
        m,
        InlineMeta {
            clean_body: "nic zvláštního".into(),
            ..Default::default()
        }
    );
    assert_eq!(parse_inline_meta("", 2026), InlineMeta::default());
}

#[test]
fn inline_meta_tags_inside_multiline_text() {
    let m = parse_inline_meta("řádek :a:\ndruhý :b: konec", 2026);
    assert_eq!(m.tags, ["a", "b"]);
    assert_eq!(m.clean_body, "řádek druhý konec");
}
