use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::shared::infra::store::testdir::TestDir;

fn backlog(root: &Path) {
    fs::create_dir_all(root.join("docs/spai")).expect("mkdir");
    fs::write(root.join("docs/spai/1.md"), "x").expect("write");
}

fn q(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

#[test]
fn merges_four_sources_once_each_with_the_cache_name() {
    let t = TestDir::new();
    let (home, cwd) = (t.path().join("home"), t.path().join("cwd"));
    let (a, db_only, scan_only, gone) = (
        t.path().join("a"),
        t.path().join("db_only"),
        t.path().join("scan_only"),
        t.path().join("gone"),
    );
    for p in [&cwd, &a, &db_only, &scan_only] {
        backlog(p);
    }
    fs::create_dir_all(cwd.join(".git")).expect("git");
    fs::create_dir_all(home.join(".pi/agent")).expect("mkdir");
    fs::write(
        home.join(".pi/agent/pi-projects-cache.json"),
        format!(
            r#"{{"projects":[{{"name":"Alpha","path":"{}"}},{{"name":"CwdName","path":"{}"}}]}}"#,
            q(&a),
            q(&cwd)
        ),
    )
    .expect("cache");
    let db_roots = vec![q(&a), q(&db_only), q(&gone)];
    let scanned: Vec<PathBuf> = vec![a.clone(), db_only.clone(), scan_only.clone()];
    let list = merge(
        &cwd.join("sub"),
        Some(&home),
        Stored {
            db_roots: &db_roots,
            scanned: &scanned,
        },
    );
    let seen: Vec<(&str, Vec<&str>)> = list
        .iter()
        .map(|l| {
            let sources = l.sources.iter().map(String::as_str).collect();
            (l.project.name.as_str(), sources)
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("CwdName", vec!["cwd", "pi-cache"]),
            ("Alpha", vec!["pi-cache", "db", "scan"]),
            ("db_only", vec!["db", "scan"]),
            ("scan_only", vec!["scan"]),
        ]
    );
}

#[test]
fn same_folder_written_differently_is_one_project() {
    let t = TestDir::new();
    let p = t.path().join("Proj");
    backlog(&p);
    let slashed = format!("{}/", q(&p));
    let db_roots = vec![slashed];
    let scanned = vec![p.clone()];
    let list = merge(
        t.path(),
        None,
        Stored {
            db_roots: &db_roots,
            scanned: &scanned,
        },
    );
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].sources, ["db", "scan"]);
    if cfg!(windows) {
        let upper = vec![q(&p).to_uppercase()];
        let list = merge(
            t.path(),
            None,
            Stored {
                db_roots: &upper,
                scanned: &scanned,
            },
        );
        assert_eq!(list.len(), 1, "case-insensitive on Windows");
    }
}

#[test]
fn scan_counts_a_folder_with_an_index_only_but_the_other_sources_do_not() {
    let t = TestDir::new();
    let p = t.path().join("idx");
    fs::create_dir_all(p.join("docs/spai")).expect("mkdir");
    fs::write(p.join("docs/spai/.index.json"), "{}").expect("write");
    let db_roots = vec![q(&p)];
    let none = merge(
        t.path(),
        None,
        Stored {
            db_roots: &db_roots,
            scanned: &[],
        },
    );
    assert!(none.is_empty());
    let scanned = vec![p];
    let some = merge(
        t.path(),
        None,
        Stored {
            db_roots: &[],
            scanned: &scanned,
        },
    );
    assert_eq!(some.len(), 1);
}
