use super::*;
use crate::shared::infra::store::testdir::TestDir;

fn backlog(root: &Path, rel: &str, files: &[&str]) {
    let dir = root.join(rel);
    fs::create_dir_all(&dir).expect("mkdir");
    for f in files {
        fs::write(dir.join(f), "x").expect("write");
    }
}

fn cache(home: &Path, json: &str) {
    fs::create_dir_all(home.join(".pi/agent")).expect("mkdir");
    fs::write(home.join(".pi/agent/pi-projects-cache.json"), json).expect("write");
}

#[test]
fn finds_docs_spai_then_pi_spai() {
    let t = TestDir::new();
    backlog(t.path(), ".pi/spai", &["a.md"]);
    assert_eq!(find_spai_dir(t.path()), Some(t.path().join(".pi/spai")));
    backlog(t.path(), "docs/spai", &["b.md"]);
    assert_eq!(find_spai_dir(t.path()), Some(t.path().join("docs/spai")));
    assert_eq!(find_spai_dir(&t.path().join("nope")), None);
}

#[test]
fn discover_lists_cwd_and_cache_projects_with_notes_only() {
    let t = TestDir::new();
    let (home, cwd) = (t.path().join("home"), t.path().join("cwd"));
    let (a, b, empty, none) = (
        t.path().join("a"),
        t.path().join("b"),
        t.path().join("empty"),
        t.path().join("none"),
    );
    backlog(&cwd, "docs/spai", &["1.md", ".index.json"]);
    fs::create_dir_all(cwd.join(".git")).expect("git");
    backlog(&a, "docs/spai", &["2.md"]);
    backlog(&b, ".pi/spai", &["3.md"]);
    backlog(&empty, "docs/spai", &[".index.json"]);
    fs::create_dir_all(&none).expect("mkdir");
    let q = |p: &Path| p.to_string_lossy().replace('\\', "/");
    cache(
        &home,
        &format!(
            r#"{{"projects":[{{"name":"Alpha","path":"{}"}},{{"name":"Beta","path":"{}"}},{{"name":"Dup","path":"{}"}},{{"name":"E","path":"{}"}},{{"name":"N","path":"{}"}}]}}"#,
            q(&a),
            q(&b),
            q(&cwd),
            q(&empty),
            q(&none)
        ),
    );
    let found = discover(&cwd.join("sub"), Some(&home));
    let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Dup", "Alpha", "Beta"], "the cache name wins");
    assert_eq!(found[2].spai_dir, b.join(".pi/spai"));
}

#[test]
fn discover_without_cache_or_cwd_backlog_is_empty() {
    let t = TestDir::new();
    assert!(discover(t.path(), Some(t.path())).is_empty());
    cache(t.path(), "not json");
    assert!(discover(t.path(), Some(t.path())).is_empty());
}
