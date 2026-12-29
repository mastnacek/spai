//! Two projects with the same folder name: unique display names, the bare name is a usage error.

use std::fs;

use super::run::select;
use super::*;
use crate::shared::infra::db::root_key;
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;

fn setup() -> (TestDir, Env, Invocation) {
    let t = TestDir::new();
    let (home, work) = (t.path().join("home"), t.path().join("work"));
    fs::create_dir_all(home.join(".pi/agent")).expect("mkdir");
    fs::create_dir_all(&work).expect("work");
    let mut cache = Vec::new();
    for parent in ["pi", "herdr"] {
        let root = t.path().join(parent).join("plugins");
        fs::create_dir_all(root.join("docs/spai")).expect("mkdir");
        fs::write(root.join("docs/spai/1.md"), "x").expect("write");
        cache.push(format!(
            r#"{{"name":"plugins","path":"{}"}}"#,
            root_key(&root)
        ));
    }
    fs::write(
        home.join(".pi/agent/pi-projects-cache.json"),
        format!(r#"{{"projects":[{}]}}"#, cache.join(",")),
    )
    .expect("cache");
    let env = Env {
        home: Some(home),
        db: Some(t.path().join("central/index.db")),
        ..Env::default()
    };
    let inv = Invocation {
        cwd: work,
        ..Invocation::default()
    };
    (t, env, inv)
}

fn named(inv: &Invocation, name: &str) -> Invocation {
    Invocation {
        project: Some(name.into()),
        ..inv.clone()
    }
}

#[test]
fn colliding_names_get_the_parent_folder() {
    let (_t, env, inv) = setup();
    let all = Invocation { all: true, ..inv };
    let mut names: Vec<String> = select(&all, &env)
        .expect("select")
        .into_iter()
        .map(|p| p.name)
        .collect();
    names.sort();
    assert_eq!(names, ["plugins (herdr)", "plugins (pi)"]);
}

#[test]
fn a_unique_name_resolves_and_the_bare_name_is_a_usage_error_listing_paths() {
    let (t, env, inv) = setup();
    let found = select(&named(&inv, "plugins (herdr)"), &env).expect("unique");
    assert_eq!(found.len(), 1);
    assert!(found[0].root.ends_with("herdr/plugins") || found[0].root.ends_with("herdr\\plugins"));
    let found = select(&named(&inv, "Plugins (PI)"), &env).expect("any case");
    assert_eq!(found[0].name, "plugins (pi)");

    let err = select(&named(&inv, "plugins"), &env).expect_err("ambiguous");
    assert_eq!(err.code(), 2);
    let message = err.to_string();
    for parent in ["pi", "herdr"] {
        let root = root_key(&t.path().join(parent).join("plugins"));
        assert!(message.contains(&root), "{message} lacks {root}");
    }
}

#[test]
fn add_with_an_ambiguous_at_name_is_a_usage_error() {
    let (_t, env, inv) = setup();
    let add = Invocation {
        text: "@plugins . Thing".to_string(),
        force: true,
        ..inv
    };
    let err = add_with(&add, &env, None, "2026-11-20 10:00:00").expect_err("ambiguous");
    assert_eq!(err.code(), 2, "{err}");
    assert!(err.to_string().contains("ambiguous"), "{err}");
}
