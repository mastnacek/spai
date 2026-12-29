//! `--fix`: repairs only the safe things and loses nothing.

use super::tests::{clean, found, fx, name, text};
use super::*;

#[test]
fn fix_repairs_symbol_spai_line_and_index_and_keeps_keys_and_body() {
    let f = fx(&clean());
    f.write(&name(1), &text(1, "todo", "x", "x "));
    f.reindex();
    f.write(
        &name(2),
        &text(2, "done", "x", "").replace("\nT2\n", "\nplain\n"),
    );
    f.write(".index.json", "{ broken");
    let files = f.listing();

    let r = f.check(true);
    assert_eq!(found(&r), []);
    assert_eq!((r.errors, r.exit_code()), (0, 0));
    let codes: Vec<&str> = r.fixed.iter().map(|x| x.code).collect();
    for code in [
        "index-invalid",
        "spai-line-missing",
        "symbol-mismatch",
        "spai-line-prefix",
    ] {
        assert!(codes.contains(&code), "{code} in {codes:?}");
    }
    assert_eq!(f.listing(), files, "no file renamed, added or deleted");

    let one = f.read(&name(1));
    assert!(one.contains("spai_symbol: '.'"), "{one}");
    assert!(one.contains("\n. T1\n"), "{one}");
    assert!(one.contains("status: todo") && one.contains("area: Notes") && one.contains("body 1"));
    let two = f.read(&name(2));
    assert!(
        two.contains("\nx T2\n\nplain\n") && two.contains("body 2"),
        "{two}"
    );
    assert!(f.read(".index.json").contains("lastId"));
    assert_eq!(f.check(false).findings.len(), 0);
}

#[test]
fn fix_rebuilds_a_stale_index_and_raises_last_id() {
    let f = fx(&clean());
    let index = f.read(".index.json");
    let stale = index
        .replace("\"lastId\": \"SPAI-003\"", "\"lastId\": \"SPAI-001\"")
        .replace("\"status\": \"done\"", "\"status\": \"todo\"");
    f.write(".index.json", &stale);
    let r = f.check(true);
    assert_eq!(found(&r), []);
    let codes: Vec<&str> = r.fixed.iter().map(|x| x.code).collect();
    assert!(
        codes.contains(&"index-row-differs") && codes.contains(&"last-id-low"),
        "{codes:?}"
    );
    assert!(f.read(".index.json").contains("\"lastId\": \"SPAI-003\""));
}

#[test]
fn a_deleted_ids_last_id_is_kept() {
    let f = fx(&clean());
    std::fs::remove_file(f.path(&name(3))).expect("own test file");
    let r = f.check(true);
    assert_eq!(
        found(&r),
        [],
        "lastId SPAI-003 is higher than the files, not a finding"
    );
    assert!(f.read(".index.json").contains("\"lastId\": \"SPAI-003\""));
}

#[test]
fn fix_never_touches_what_it_cannot_repair_safely() {
    let f = fx(&clean());
    let dup = "2026-11-19-SPAI-001-other.md";
    f.write(dup, &text(1, "todo", ".", ". "));
    f.reindex();
    let broken = "# SPAI-002: T2\n\nno frontmatter\n";
    f.write(&name(2), broken);
    let odd = text(3, "fuckup", "", "- ").replace("spai_symbol: ''\n", "");
    f.write(&name(3), &odd);
    let files = f.listing();

    let r = f.check(true);
    assert_eq!(f.listing(), files);
    assert_eq!(f.read(&name(2)), broken);
    assert_eq!(f.read(&name(3)), odd, "an unknown status is not touched");
    let codes: Vec<&str> = r.findings.iter().map(|x| x.code).collect();
    for code in ["duplicate-id", "frontmatter-missing", "status-unknown"] {
        assert!(codes.contains(&code), "{code} in {codes:?}");
    }
    assert_eq!(r.exit_code(), 4);
}

#[test]
fn a_missing_spai_line_is_added_from_the_title_and_warnings_are_left() {
    let f = fx(&clean());
    let pending = text(1, "todo", ".", "")
        .replace("\nT1\n", "\nnote\n")
        .replace("area:", "pending: [embed]\narea:");
    f.write(&name(1), &pending);
    f.reindex();
    let r = f.check(true);
    assert_eq!(found(&r), [("pending-left", name(1).as_str())]);
    assert_eq!(r.findings[0].fix, Some(FIX_REINDEX));
    assert_eq!((r.errors, r.warnings, r.exit_code()), (0, 1, 0));
    let got = f.read(&name(1));
    assert!(
        got.contains("pending: [embed]") && got.contains("\n. T1\n\nnote\n"),
        "{got}"
    );
    assert_eq!(r.fixed.len(), 1);
    assert_eq!(r.fixed[0].code, "spai-line-missing");
}
