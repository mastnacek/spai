//! Ports of `slugify`, `getNextId` and `idsFromFileNames` tests (storage.test.ts,
//! index-drift / SPAI-009).

use super::*;

#[test]
fn slugify_strips_diacritics_and_normalizes() {
    assert_eq!(slugify("Příliš žluťoučký kůň"), "prilis-zlutoucky-kun");
    assert_eq!(slugify("Refactor(Core): Fix!"), "refactorcore-fix");
}

#[test]
fn slugify_separators_and_edges() {
    assert_eq!(slugify("  --Hello__World--  "), "hello-world");
    assert_eq!(slugify("a - b _ c"), "a-b-c");
    assert_eq!(slugify("a!!!b"), "ab");
    assert_eq!(slugify("a ! b"), "a-b");
    assert_eq!(slugify("!!!"), "");
    assert_eq!(slugify(""), "");
    assert_eq!(slugify("Łódź ß 日本"), "odz");
    assert_eq!(slugify("a\u{a0}b"), "a-b", "no-break space is JS \\s");
}

#[test]
fn slugify_cuts_at_50_without_retrimming() {
    let long = "fix record spai item index clobbering on concurrent calls";
    assert_eq!(
        slugify(long),
        "fix-record-spai-item-index-clobbering-on-concurren"
    );
    assert_eq!(slugify(long).chars().count(), 50);
    // The cut falls right after a dash: pi-spai keeps it.
    let dashed = format!("{} b", "a".repeat(49));
    assert_eq!(slugify(&dashed), format!("{}-", "a".repeat(49)));
}

#[test]
fn file_name_layout_and_fallback() {
    assert_eq!(
        file_name("2026-10-14", "SPAI-007", "Přidat příkaz"),
        "2026-10-14-SPAI-007-pridat-prikaz.md"
    );
    assert_eq!(
        file_name("2026-10-14", "SPAI-008", "!!!"),
        "2026-10-14-SPAI-008-polozka.md"
    );
}

#[test]
fn next_id_sequence() {
    let none: [&str; 0] = [];
    assert_eq!(next_id(&none, &none), "SPAI-001");
    assert_eq!(next_id(&["SPAI-001"], &none), "SPAI-002");
    assert_eq!(next_id(&["SPAI-001", "SPAI-009"], &none), "SPAI-010");
    assert_eq!(next_id(&["spai-099"], &none), "SPAI-100");
    assert_eq!(next_id(&["SPAI-999"], &none), "SPAI-1000");
}

#[test]
fn next_id_ignores_malformed_index_ids() {
    let none: [&str; 0] = [];
    assert_eq!(
        next_id(&["SPAI-", "SPAI-x", "foo", "SPAI-007-x", "é"], &none),
        "SPAI-001"
    );
}

#[test]
fn next_id_takes_the_maximum_of_index_and_files() {
    // SPAI-009: an item the index never saw must still advance the counter.
    let index = ["SPAI-001", "SPAI-004"];
    let files = [
        "2026-10-05-SPAI-005-pekna-prace.md",
        "2026-09-24-SPAI-001-x.md",
    ];
    assert_eq!(next_id(&index, &files), "SPAI-006");
    assert_eq!(next_id(&["SPAI-008"], &files), "SPAI-009");
}

#[test]
fn ids_from_file_names_dedupes_and_normalizes() {
    let names = [
        "2026-09-25-SPAI-002-a.md",
        "2026-10-05-spai-005-b.md",
        "2026-10-14-SPAI-005-c.md",
        "notes.txt",
        "2026-10-14-SPAI-x-d.md",
    ];
    assert_eq!(ids_from_file_names(&names), ["SPAI-002", "SPAI-005"]);
}

#[test]
fn id_from_file_name_uses_first_real_id() {
    assert_eq!(
        id_from_file_name("2026-09-25-SPAI-002-fix.md").as_deref(),
        Some("SPAI-002")
    );
    assert_eq!(
        id_from_file_name("spai-x-SPAI-012-y.md").as_deref(),
        Some("SPAI-012")
    );
    assert_eq!(id_from_file_name("readme.md"), None);
}

#[test]
fn record_file_names_end_at_a_whole_word() {
    let title = "A record can be blocked by another; ready lists only unblocked todos";
    let slug = word_slug(title);
    assert_eq!(slug, "a-record-can-be-blocked-by-another-ready-lists");
    assert!(slug.chars().count() <= 50 && !slug.ends_with('-'));
    assert_eq!(
        record_file_name("2026-11-20", "SPAI-001", title),
        "2026-11-20-SPAI-001-a-record-can-be-blocked-by-another-ready-lists.md"
    );
    // Short slugs and a cut that lands exactly on a word end stay whole.
    assert_eq!(word_slug("Fix the index"), "fix-the-index");
    let exact = format!("{} b", "a".repeat(50));
    assert_eq!(word_slug(&exact), "a".repeat(50));
    // One word longer than the limit is cut hard.
    assert_eq!(word_slug(&"a".repeat(60)), "a".repeat(50));
    // pi-spai's own cut is unchanged.
    assert_eq!(
        file_name(
            "2026-09-28",
            "SPAI-002",
            "Fix record spai item index clobbering on concurrent calls"
        ),
        "2026-09-28-SPAI-002-fix-record-spai-item-index-clobbering-on-concurren.md"
    );
}

#[test]
fn title_from_the_slug_of_a_file_name() {
    assert_eq!(
        title_from_file_name("2026-10-05-SPAI-021-hello-world.md").as_deref(),
        Some("hello world")
    );
    assert_eq!(
        title_from_file_name("2026-10-05-SPAI-020-420peněz.md").as_deref(),
        Some("420peněz")
    );
    assert_eq!(title_from_file_name("2026-10-05-SPAI-021-polozka.md"), None);
    assert_eq!(title_from_file_name("2026-10-05-SPAI-021.md"), None);
    assert_eq!(title_from_file_name("notes.md"), None);
}
