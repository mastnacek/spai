//! One crafted backlog per finding.

use super::tests::{Fx, NOW, clean, found, fx, name, text};
use super::*;

fn one(f: &Fx) -> Vec<(&'static str, String)> {
    f.check(false)
        .findings
        .into_iter()
        .map(|x| (x.code, x.file))
        .collect()
}

fn with(file_n: u32, content: &str) -> Fx {
    let f = fx(&clean());
    f.write(&name(file_n), content);
    f.reindex();
    f
}

#[test]
fn duplicate_id_names_both_files() {
    let f = fx(&clean());
    let other = "2026-11-19-SPAI-001-other.md";
    f.write(other, &text(1, "todo", ".", ". "));
    let r = f.check(false);
    let dup: Vec<_> = r
        .findings
        .iter()
        .filter(|x| x.code == "duplicate-id")
        .collect();
    assert_eq!(dup.len(), 1);
    assert!(dup[0].message.contains("2 soubory"), "{}", dup[0].message);
    assert!(dup[0].message.contains(other) && dup[0].message.contains(&name(1)));
    assert_eq!(dup[0].id, "SPAI-001");
    assert_eq!(dup[0].fix, Some(FIX_RENUMBER));
}

#[test]
fn id_in_the_file_name_must_match_the_heading() {
    let f = with(
        1,
        &text(1, "todo", ".", ". ").replace("# SPAI-001:", "# SPAI-002:"),
    );
    let r = f.check(false);
    assert_eq!(found(&r), [("id-mismatch", name(1).as_str())]);
    assert!(
        r.findings[0].message.contains("SPAI-001") && r.findings[0].message.contains("SPAI-002")
    );
    let f = with(
        1,
        &text(1, "todo", ".", ". ").replace("# SPAI-001: T1\n\n", ""),
    );
    assert_eq!(one(&f), [("id-mismatch", name(1))]);
    let f = fx(&clean());
    f.write("notes.md", &text(4, "todo", ".", ". "));
    f.reindex();
    assert_eq!(one(&f), [("id-mismatch", "notes.md".to_string())]);
}

#[test]
fn frontmatter_must_exist_and_have_type_title_status() {
    let f = with(1, "# SPAI-001: T1\n\n. T1\n");
    assert_eq!(one(&f), [("frontmatter-missing", name(1))]);
    assert_eq!(f.check(false).findings[0].fix, None);

    let f = with(1, &text(1, "todo", ".", ". ").replace("type: Todo\n", ""));
    let r = f.check(false);
    assert_eq!(found(&r), [("key-missing", name(1).as_str())]);
    assert!(r.findings[0].message.contains("type"));

    let f = with(
        1,
        &text(1, "todo", ".", ". ").replace("title: \"T1\"", "title: \"\""),
    );
    let r = f.check(false);
    assert_eq!(found(&r), [("key-missing", name(1).as_str())]);
    assert!(r.findings[0].message.contains("title") && r.findings[0].message.contains("prázdný"));

    let f = with(1, &text(1, "todo", ".", ". ").replace("status: todo\n", ""));
    assert_eq!(
        one(&f),
        [("key-missing", name(1))],
        "no status: no status checks"
    );
}

#[test]
fn unknown_status_and_type_are_warnings() {
    for status in ["fuckup", "health", "skutek", "win"] {
        let f = with(
            1,
            &text(1, status, "", "- ").replace("spai_symbol: ''\n", ""),
        );
        let r = f.check(false);
        assert_eq!(
            found(&r),
            [("status-unknown", name(1).as_str())],
            "{status}"
        );
        assert_eq!((r.errors, r.warnings), (0, 1));
    }
    let f = with(
        1,
        &text(1, "todo", ".", ". ").replace("type: Todo", "type: Win"),
    );
    assert_eq!(one(&f), [("type-unknown", name(1))]);
}

#[test]
fn symbol_must_match_the_status() {
    let f = with(1, &text(1, "todo", "x", ". "));
    let r = f.check(false);
    assert_eq!(found(&r), [("symbol-mismatch", name(1).as_str())]);
    assert_eq!(r.findings[0].fix, Some(FIX_SELF));
    let f = with(
        1,
        &text(1, "todo", ".", ". ").replace("spai_symbol: '.'\n", ""),
    );
    assert_eq!(
        one(&f),
        [("symbol-mismatch", name(1))],
        "a missing symbol too"
    );
}

#[test]
fn spai_line_must_exist_and_match_the_status() {
    let f = with(1, &text(1, "todo", ".", "x "));
    let r = f.check(false);
    assert_eq!(found(&r), [("spai-line-prefix", name(1).as_str())]);
    assert!(r.findings[0].message.contains("x ") && r.findings[0].message.contains(". "));
    let f = with(
        1,
        &text(1, "todo", ".", "").replace("\nT1\n", "\nplain text\n"),
    );
    assert_eq!(one(&f), [("spai-line-missing", name(1))]);
    let f = with(
        1,
        &text(1, "todo", ".", "X ")
            .replace("status: todo", "status: done")
            .replace("'.'", "'x'"),
    );
    assert!(one(&f).is_empty(), "X is a prefix of done too");
}

#[test]
fn blockers_must_exist_and_must_not_form_a_cycle() {
    let blocked = |by: &str| {
        text(1, "todo", ".", ". ").replace("area:", &format!("blocked_by: [{by}]\narea:"))
    };
    let f = with(1, &blocked("SPAI-002, SPAI-099"));
    let r = f.check(false);
    assert_eq!(found(&r), [("blocked-missing", name(1).as_str())]);
    assert!(r.findings[0].message.contains("SPAI-099"));

    let f = with(1, &blocked("SPAI-002"));
    let two = text(2, "done", "x", "x ").replace("area:", "blocked_by: [SPAI-001]\narea:");
    f.write(&name(2), &two);
    let r = f.check(false);
    assert_eq!(
        found(&r),
        [
            ("blocked-cycle", name(1).as_str()),
            ("blocked-cycle", name(2).as_str())
        ]
    );
    let f = with(1, &blocked("SPAI-001"));
    assert_eq!(
        one(&f),
        [("blocked-cycle", name(1))],
        "a record blocking itself"
    );
}

#[test]
fn english_record_needs_title_cs_and_pending_is_left_for_reindex() {
    let en = text(1, "todo", ".", ". ").replace("area:", "lang: en\narea:");
    let f = with(1, &en);
    let r = f.check(false);
    assert_eq!(found(&r), [("title-cs-missing", name(1).as_str())]);
    assert_eq!(
        (r.findings[0].severity, r.findings[0].fix),
        (Severity::Warning, Some(FIX_REINDEX))
    );
    let f = with(
        1,
        &en.replace(
            "lang: en",
            "lang: en\ntitle_cs: \"Ú1\"\npending: [embed, translate_cs]",
        ),
    );
    let r = f.check(false);
    assert_eq!(found(&r), [("pending-left", name(1).as_str())]);
    assert!(r.findings[0].message.contains("embed"));
}

#[test]
fn the_index_must_follow_the_files() {
    let f = fx(&clean());
    let index = f.read(".index.json");

    f.write(
        ".index.json",
        &index.replace("\"status\": \"done\"", "\"status\": \"todo\""),
    );
    assert_eq!(one(&f), [("index-row-differs", name(2))]);

    f.write(
        ".index.json",
        &index.replace("\"title\": \"T3\"", "\"title\": \"Old\""),
    );
    assert_eq!(one(&f), [("index-row-differs", name(3))]);

    f.write(".index.json", &index.replace(&name(3), "gone.md"));
    assert_eq!(
        one(&f),
        [
            ("index-row-missing", name(3)),
            ("index-row-extra", "gone.md".to_string())
        ]
    );

    f.write(
        ".index.json",
        &index.replace("\"lastId\": \"SPAI-003\"", "\"lastId\": \"SPAI-002\""),
    );
    assert_eq!(one(&f), [("last-id-low", ".index.json".to_string())]);

    f.write(".index.json", "{ not json");
    assert_eq!(one(&f), [("index-invalid", ".index.json".to_string())]);
    std::fs::remove_file(f.path(".index.json")).expect("own file");
    assert_eq!(one(&f), [("index-missing", ".index.json".to_string())]);
    assert!(index.contains(NOW) && f.check(false).findings[0].fix == Some(FIX_SELF));
}

#[test]
fn an_empty_backlog_without_an_index_is_clean() {
    let f = fx(&[]);
    let _ = std::fs::remove_file(f.path(".index.json"));
    assert!(one(&f).is_empty());
}

#[test]
fn an_unreadable_file_is_reported() {
    let f = fx(&clean());
    std::fs::write(f.path("2026-11-19-SPAI-007-bad.md"), [0xff_u8, 0xfe, 0x00]).expect("write");
    let r = f.check(false);
    assert!(
        r.findings
            .iter()
            .any(|x| x.code == "file-unreadable" && x.severity == Severity::Error)
    );
}
