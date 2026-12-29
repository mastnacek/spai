//! `.index.json` shape and `IndexEntry::from`.

use super::*;
use crate::shared::kernel::model::{NoteType, Status};

fn record() -> SpaiRecord {
    let mut r = SpaiRecord::new("SPAI-002", "Fix the thing");
    r.kind = NoteType::Todo;
    r.status = Status::Done;
    r.symbol = "x".into();
    r.timestamp = "2026-09-28 17:27:30".into();
    r.tags = vec!["bug".into(), "concurrency".into()];
    r.facets.priority = Some("high".into());
    r.facets.project = Some("pi-spai".into());
    r.facets.project_path = Some("D:/p/pi-spai".into());
    r.body = "x Fix the thing @pi-spai !high :bug:concurrency:".into();
    r
}

#[test]
fn entry_from_record() {
    let e = IndexEntry::from(&record(), "2026-09-28-SPAI-002-fix-the-thing.md");
    assert_eq!(e.id, "SPAI-002");
    assert_eq!(e.kind, "Todo");
    assert_eq!(e.status, "done");
    assert_eq!(e.symbol, "x");
    assert_eq!(e.tags, ["bug", "concurrency"]);
    assert_eq!(e.priority.as_deref(), Some("high"));
    assert_eq!(e.deadline, None);
    assert_eq!(e.project_path.as_deref(), Some("D:/p/pi-spai"));
    assert_eq!(e.file, "2026-09-28-SPAI-002-fix-the-thing.md");
    assert_eq!(e.database_path, None);
    assert_eq!(e.steps, None);
}

#[test]
fn entry_json_is_camel_case_and_omits_empty_optionals() {
    let json = serde_json::to_string(&IndexEntry::from(&record(), "f.md")).unwrap_or_default();
    assert_eq!(
        json,
        r#"{"id":"SPAI-002","title":"Fix the thing","type":"Todo","status":"done","symbol":"x","timestamp":"2026-09-28 17:27:30","tags":["bug","concurrency"],"priority":"high","project":"pi-spai","projectPath":"D:/p/pi-spai","file":"f.md"}"#
    );
}

#[test]
fn entry_steps_and_database_path() {
    let mut r = record();
    r.body = ". a\n\n## Plán\n- [x] one\n- [ ] two\n- [ ] three".into();
    r.facets.extra.push("  database_path: D:/x/db".into());
    let e = IndexEntry::from(&r, "f.md");
    assert_eq!(e.steps, Some(Steps { done: 1, total: 3 }));
    assert_eq!(e.database_path.as_deref(), Some("D:/x/db"));
    let json = serde_json::to_string(&e).unwrap_or_default();
    assert!(json.contains(r#""steps":{"done":1,"total":3}"#));
    assert!(json.contains(r#""databasePath":"D:/x/db""#));
}

#[test]
fn index_roundtrip_and_format() {
    let mut idx = Index::new("2026-10-14 18:48:39");
    idx.records.push(IndexEntry::from(&record(), "f.md"));
    let text = idx.to_json().unwrap_or_default();
    assert!(text.starts_with("{\n  \"version\": 1,\n  \"lastUpdated\": \"2026-10-14 18:48:39\",\n  \"records\": [\n    {\n      \"id\""));
    assert!(text.ends_with("}\n"));
    assert_eq!(Index::from_json(&text).ok(), Some(idx));
}

#[test]
fn empty_tags_stay_an_empty_array_and_unknown_keys_are_ignored() {
    let text = r#"{"version":1,"lastUpdated":"t","records":[
        {"id":"SPAI-001","title":"t","type":"Todo","status":"note","symbol":"-",
         "timestamp":"x","tags":[],"file":"f.md","filePath":"/ignored","extra":1}]}"#;
    let idx = Index::from_json(text).unwrap_or_else(|e| panic!("{e}"));
    assert!(idx.records[0].tags.is_empty());
    assert!(idx.to_json().unwrap_or_default().contains("\"tags\": []"));
}

#[test]
fn blocked_by_is_in_the_index_as_blocked_by_camel_case() {
    let mut r = record();
    let none = IndexEntry::from(&r, "f.md");
    assert!(none.blocked_by.is_empty());
    assert!(
        !serde_json::to_string(&none)
            .unwrap_or_default()
            .contains("blockedBy")
    );
    r.blocked_by = vec!["SPAI-002".into()];
    let json = serde_json::to_string(&IndexEntry::from(&r, "f.md")).unwrap_or_default();
    assert!(json.contains("\"blockedBy\":[\"SPAI-002\"]"), "{json}");
}

#[test]
fn unknown_keys_and_a_higher_version_are_inherited_by_file_name() {
    let text = r#"{"version":3,"lastUpdated":"x","generator":"g","records":[
        {"id":"SPAI-002","file":"f.md","note":[1],"title":"Fix the thing"}]}"#;
    let old = Index::from_json(text).expect("old");
    assert_eq!(old.version, 3);
    let mut new = Index::new("now");
    new.records.push(IndexEntry::from(&record(), "f.md"));
    new.records.push(IndexEntry::from(&record(), "other.md"));
    new.inherit(&old);
    assert_eq!(new.version, 3);
    assert_eq!(new.extra.get("generator"), Some(&serde_json::json!("g")));
    assert_eq!(new.records[0].extra.get("note"), Some(&serde_json::json!([1])));
    assert!(new.records[1].extra.is_empty());
    let json = new.to_json().expect("json");
    assert!(json.contains("\"generator\": \"g\"") && json.contains("\"note\""), "{json}");
    // A lower version is never written over a higher one, a new index stays 1.
    let mut low = Index::new("now");
    low.inherit(&Index::new("then"));
    assert_eq!(low.version, 1);
}
