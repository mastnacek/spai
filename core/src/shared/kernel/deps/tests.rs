use super::*;

fn rec(id: &str, status: Status, blocked_by: &[&str]) -> SpaiRecord {
    let mut r = SpaiRecord::new(id, "t");
    r.status = status;
    r.blocked_by = blocked_by.iter().map(|s| s.to_string()).collect();
    r
}

fn graph(records: &[SpaiRecord]) -> Graph {
    Graph::new(records.iter().map(|r| ("x.md", r)))
}

#[test]
fn number_reads_the_three_spellings() {
    assert_eq!(number("SPAI-007"), Some(7));
    assert_eq!(number("spai-7"), Some(7));
    assert_eq!(number("7"), Some(7));
    assert_eq!(number("SPAI-"), None);
    assert_eq!(number("abc"), None);
}

#[test]
fn open_missing_and_resolved_blockers_are_told_apart() {
    let g = graph(&[
        rec("SPAI-001", Status::Todo, &[]),
        rec("SPAI-002", Status::Done, &[]),
        rec("SPAI-003", Status::Cancelled, &[]),
        rec("SPAI-004", Status::Working, &[]),
    ]);
    let ids: Vec<String> = [
        "SPAI-001", "SPAI-002", "SPAI-003", "SPAI-004", "SPAI-009", "junk",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let b = g.blockers(&ids);
    assert_eq!(b.open, ["SPAI-001", "SPAI-004"]);
    assert_eq!(b.missing, ["SPAI-009", "junk"]);
}

#[test]
fn id_comes_from_the_file_name_when_the_record_has_none() {
    let r = rec("", Status::Done, &[]);
    let g = Graph::new([("2026-11-01-SPAI-005-x.md", &r)]);
    assert!(g.blockers(&["SPAI-5".to_string()]).open.is_empty());
    assert!(g.blockers(&["SPAI-5".to_string()]).missing.is_empty());
}

#[test]
fn depends_on_follows_chains_and_survives_loops() {
    let g = graph(&[
        rec("SPAI-001", Status::Todo, &["SPAI-002"]),
        rec("SPAI-002", Status::Todo, &["SPAI-003"]),
        rec("SPAI-003", Status::Todo, &[]),
        rec("SPAI-004", Status::Todo, &["SPAI-005"]),
        rec("SPAI-005", Status::Todo, &["SPAI-004"]),
    ]);
    assert!(g.depends_on(1, 2));
    assert!(g.depends_on(1, 3));
    assert!(!g.depends_on(3, 1));
    assert!(!g.depends_on(1, 4));
    assert!(g.depends_on(4, 4));
}
