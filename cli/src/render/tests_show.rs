use spai_core::features::show;
use spai_core::shared::entries::Entry;

use super::read::show as render;

fn report(body_cs: Option<&str>, stale: bool, english: bool) -> show::Report {
    show::Report {
        entry: Entry {
            project: "demo".to_string(),
            project_path: "D:/demo".to_string(),
            id: "SPAI-001".to_string(),
            file: "f.md".to_string(),
            path: "D:/demo/docs/spai/f.md".to_string(),
            status: "todo".to_string(),
            symbol: ".".to_string(),
            kind: "Todo".to_string(),
            title: "Fix the index".to_string(),
            title_cs: Some("Oprav index".to_string()),
            tags: Vec::new(),
            priority: None,
            deadline: None,
            timestamp: "2026-11-20 10:00:00".to_string(),
            steps: None,
            blocked_by: Vec::new(),
            open_blockers: None,
        },
        body: ". Fix the index\n\n- [ ] one".to_string(),
        log: Vec::new(),
        done_evidence: None,
        body_cs: body_cs.map(str::to_string),
        body_cs_stale: stale,
        english,
    }
}

#[test]
fn the_czech_title_and_body_are_shown_with_a_note() {
    let out = render(&report(Some(". Oprav index\n\n- [ ] jeden"), false, false));
    assert!(
        out.starts_with("SPAI-001  Oprav index (překlad)\n"),
        "{out}"
    );
    assert!(
        out.contains("- [ ] jeden") && !out.contains("- [ ] one"),
        "{out}"
    );
}

#[test]
fn without_a_copy_or_with_a_stale_one_the_body_is_english() {
    for stale_copy in [None, Some(". Oprav index\n\n- [ ] jeden")] {
        let out = render(&report(stale_copy, stale_copy.is_some(), false));
        assert!(out.contains("- [ ] one") && !out.contains("jeden"), "{out}");
        assert!(
            out.starts_with("SPAI-001  Oprav index (překlad)\n"),
            "{out}"
        );
    }
}

#[test]
fn lang_en_shows_the_original() {
    let out = render(&report(Some(". Oprav index\n\n- [ ] jeden"), false, true));
    assert!(out.starts_with("SPAI-001  Fix the index\n"), "{out}");
    assert!(
        out.contains("- [ ] one") && !out.contains("(překlad)"),
        "{out}"
    );
}
