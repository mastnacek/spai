//! Real pi-spai backlog (`tests/fixtures/pi-spai`, byte-exact copies): every file
//! must survive `parse_markdown` → `format_markdown` unchanged and give the
//! index row pi-spai wrote.

use std::fs;
use std::path::PathBuf;

use spai_core::shared::kernel::index::{Index, IndexEntry};
use spai_core::shared::kernel::naming::{file_name, ids_from_file_names, next_id};
use spai_core::shared::kernel::record::{format_markdown, parse_markdown};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pi-spai")
}

fn markdown_files() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = fs::read_dir(fixtures())
        .unwrap_or_else(|e| panic!("fixtures: {e}"))
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let text = fs::read_to_string(entry.path()).ok()?;
            name.ends_with(".md").then_some((name, text))
        })
        .collect();
    files.sort();
    files
}

fn index() -> Index {
    let text = fs::read_to_string(fixtures().join(".index.json")).unwrap_or_default();
    Index::from_json(&text).unwrap_or_else(|e| panic!(".index.json: {e}"))
}

#[test]
fn every_file_round_trips_byte_for_byte() {
    let files = markdown_files();
    assert_eq!(files.len(), 10, "all pi-spai fixtures present");
    for (name, text) in files {
        let record = parse_markdown(&text);
        assert!(!record.id.is_empty(), "{name}: id");
        assert_eq!(format_markdown(&record), text, "{name}");
    }
}

/// Names of the fields in which two index rows differ.
fn differing_fields(a: &IndexEntry, b: &IndexEntry) -> Vec<&'static str> {
    let (Ok(a), Ok(b)) = (serde_json::to_value(a), serde_json::to_value(b)) else {
        return vec!["<json>"];
    };
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
        return vec!["<json>"];
    };
    [
        "id",
        "title",
        "type",
        "status",
        "symbol",
        "timestamp",
        "tags",
        "priority",
        "deadline",
        "project",
        "projectPath",
        "file",
        "databasePath",
        "steps",
    ]
    .into_iter()
    .filter(|k| a.get(*k) != b.get(*k))
    .collect()
}

#[test]
fn every_indexed_file_gives_the_index_row_of_pi_spai() {
    let index = index();
    let mut checked = 0;
    for (name, text) in markdown_files() {
        let Some(expected) = index.records.iter().find(|e| e.file == name) else {
            continue; // SPAI-005 of 2026-10-05 was never indexed by pi-spai (SPAI-009)
        };
        let entry = IndexEntry::from(&parse_markdown(&text), &name);
        // Drift in the corpus itself (SPAI-004 in action): these files were edited
        // after the index row was written; the files are right, the rows are stale.
        let stale: &[&str] = if name.contains("-SPAI-003-") {
            &["status", "symbol", "deadline"] // done/x and a deadline added later
        } else if name.contains("-SPAI-005-record") || name.contains("-SPAI-006-") {
            &["status", "symbol", "projectPath"] // cancelled/z, backslash path
        } else {
            &[]
        };
        assert_eq!(differing_fields(&entry, expected), stale, "{name}");
        checked += 1;
    }
    assert_eq!(checked, index.records.len(), "every index row has its file");
}

#[test]
fn index_json_round_trips() {
    let text = fs::read_to_string(fixtures().join(".index.json")).unwrap_or_default();
    let again = index().to_json().unwrap_or_default();
    assert_eq!(again, text.replace("\r\n", "\n"));
}

#[test]
fn file_names_match_slugs_of_titles() {
    // pi-spai slugs the *cleaned* title, which is the frontmatter title for
    // these records; the date prefix comes from the timestamp.
    for (name, text) in markdown_files() {
        let r = parse_markdown(&text);
        let date = r.timestamp.split(' ').next().unwrap_or_default();
        assert_eq!(file_name(date, &r.id, &r.title), name);
    }
}

#[test]
fn next_id_sees_the_file_the_index_never_saw() {
    let index_ids: Vec<String> = index().records.iter().map(|e| e.id.clone()).collect();
    let names: Vec<String> = markdown_files().into_iter().map(|(n, _)| n).collect();
    assert_eq!(
        ids_from_file_names(&names).len(),
        9,
        "SPAI-005 appears twice"
    );
    assert_eq!(next_id(&index_ids, &names), "SPAI-010");
}
