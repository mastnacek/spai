use std::fs;
use std::path::Path;

use super::config::{ScanConfig, load};
use super::scan::scan;
use crate::shared::infra::store::testdir::TestDir;

fn backlog(root: &Path, rel: &str, file: &str) {
    let dir = root.join(rel);
    fs::create_dir_all(&dir).expect("mkdir");
    fs::write(dir.join(file), "x").expect("write");
}

fn cfg(root: &Path, depth: usize, excluded: &[&Path]) -> ScanConfig {
    ScanConfig {
        roots: vec![root.to_path_buf()],
        max_depth: depth,
        excluded: excluded.iter().map(|p| p.to_path_buf()).collect(),
        ..ScanConfig::default()
    }
}

fn names(cfg: &ScanConfig) -> Vec<String> {
    scan(cfg).into_iter().map(|f| f.name).collect()
}

#[test]
fn finds_nested_projects_with_md_or_index_json_only() {
    let t = TestDir::new();
    backlog(&t.path().join("a"), "docs/spai", "1.md");
    backlog(&t.path().join("group/b"), ".pi/spai", ".index.json");
    backlog(&t.path().join("group/c"), "docs/spai", ".hidden.md");
    fs::create_dir_all(t.path().join("empty/docs/spai")).expect("mkdir");
    assert_eq!(names(&cfg(t.path(), 5, &[])), ["a", "b"]);
}

#[test]
fn skips_excluded_hidden_and_build_folders() {
    let t = TestDir::new();
    let p = t.path();
    for dir in [
        "keep",
        "skip/in",
        "node_modules/x",
        "target/x",
        "dist/x",
        ".hid/x",
    ] {
        backlog(&p.join(dir), "docs/spai", "1.md");
    }
    assert_eq!(names(&cfg(p, 5, &[&p.join("skip")])), ["keep"]);
}

#[test]
fn depth_limit_counts_folders_below_the_root() {
    let t = TestDir::new();
    backlog(&t.path().join("one"), "docs/spai", "1.md");
    backlog(&t.path().join("one/two/three"), "docs/spai", "1.md");
    assert_eq!(names(&cfg(t.path(), 1, &[])), ["one"]);
    assert_eq!(names(&cfg(t.path(), 2, &[])), ["one"]);
    assert_eq!(names(&cfg(t.path(), 3, &[])), ["one", "three"]);
    backlog(t.path(), "docs/spai", "1.md");
    assert_eq!(scan(&cfg(t.path(), 0, &[])).len(), 1, "the root itself");
}

#[test]
fn does_not_descend_into_a_backlog_and_finds_projects_beside_it() {
    let t = TestDir::new();
    let p = t.path().join("outer");
    backlog(&p, "docs/spai", "1.md");
    backlog(&p.join("docs/spai/inner"), "docs/spai", "2.md");
    backlog(&p.join("sub"), "docs/spai", "3.md");
    assert_eq!(names(&cfg(t.path(), 6, &[])), ["outer", "sub"]);
}

#[test]
fn config_reads_pi_projects_json_and_defaults() {
    let t = TestDir::new();
    assert_eq!(load(Some(t.path())), ScanConfig::default());
    assert_eq!(ScanConfig::default().max_depth, 5);
    assert_eq!(ScanConfig::default().interval_min, 30);
    backlog(t.path(), ".pi/agent", "pi-projects.json");
    fs::write(
        t.path().join(".pi/agent/pi-projects.json"),
        r#"{"roots":["D:/x"],"excludedPaths":["D:/x/old"],"maxDepth":3,"rescanIntervalMinutes":5,"sortBy":"name"}"#,
    )
    .expect("write");
    let c = load(Some(t.path()));
    assert_eq!(c.roots, [Path::new("D:/x")]);
    assert_eq!(c.excluded, [Path::new("D:/x/old")]);
    assert_eq!((c.max_depth, c.interval_min), (3, 5));
}
