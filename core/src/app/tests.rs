use std::fs;
use std::path::Path;

use super::run::select;
use super::*;
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;

#[test]
fn every_command_of_the_design_is_listed_once() {
    let names: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
    for expected in [
        "add",
        "similar",
        "list",
        "show",
        "set",
        "delete",
        "dep",
        "ready",
        "search",
        "status",
        "projects",
        "reindex",
        "calibrate",
        "help",
    ] {
        assert_eq!(
            names.iter().filter(|n| **n == expected).count(),
            1,
            "{expected}"
        );
    }
}

#[test]
fn ready_commands_have_a_usage_line() {
    let ready: Vec<&str> = COMMANDS
        .iter()
        .filter(|c| c.ready)
        .map(|c| c.name)
        .collect();
    assert_eq!(
        ready,
        [
            "add",
            "similar",
            "list",
            "show",
            "set",
            "log",
            "delete",
            "renumber",
            "dep",
            "ready",
            "check",
            "search",
            "status",
            "where",
            "projects",
            "reindex",
            "calibrate",
            "help"
        ]
    );
    assert!(COMMANDS.iter().all(|c| c.ready == !c.usage.is_empty()));
    assert!(command("list").is_some_and(|c| c.ready));
    assert!(command("nope").is_none());
}

#[test]
fn clock_is_local_time_in_the_store_format() {
    let now = chrono::NaiveDateTime::parse_from_str(&now_string(), "%Y-%m-%d %H:%M:%S")
        .expect("store format");
    let drift = (chrono::Local::now().naive_local() - now)
        .num_seconds()
        .abs();
    assert!(drift < 5, "{drift} s from local time");
}

fn backlog(root: &Path) {
    fs::create_dir_all(root.join("docs/spai")).expect("mkdir");
    fs::write(root.join("docs/spai/a.md"), "x").expect("write");
}

#[test]
fn select_project_all_and_cwd() {
    let t = TestDir::new();
    let (home, one, two) = (
        t.path().join("home"),
        t.path().join("one"),
        t.path().join("two"),
    );
    backlog(&one);
    backlog(&two);
    fs::create_dir_all(home.join(".pi/agent")).expect("mkdir");
    let q = |p: &Path| p.to_string_lossy().replace('\\', "/");
    fs::write(
        home.join(".pi/agent/pi-projects-cache.json"),
        format!(r#"{{"projects":[{{"name":"two","path":"{}"}}]}}"#, q(&two)),
    )
    .expect("write");
    let env = Env {
        home: Some(home),
        ..Env::default()
    };
    let inv = Invocation {
        cwd: one.clone(),
        ..Invocation::default()
    };
    fs::create_dir_all(one.join(".git")).expect("git");
    let by_cwd = select(&inv, &env).expect("cwd project");
    assert_eq!(by_cwd[0].root, one);
    let explicit = Invocation {
        project: Some(two.clone()),
        ..inv.clone()
    };
    assert_eq!(select(&explicit, &env).expect("project")[0].root, two);
    let all = Invocation {
        all: true,
        ..inv.clone()
    };
    assert_eq!(select(&all, &env).expect("all").len(), 2);
    let missing = Invocation {
        project: Some(t.path().join("nope")),
        ..inv
    };
    assert!(select(&missing, &env).is_err());
}

#[test]
fn real_reindex_without_a_key_is_refused_and_dry_run_is_not() {
    let t = TestDir::new();
    backlog(t.path());
    let env = Env::default();
    let inv = Invocation {
        cwd: t.path().to_path_buf(),
        project: Some(t.path().to_path_buf()),
        ..Invocation::default()
    };
    let err = reindex(&inv, &env).expect_err("no key").to_string();
    assert!(err.contains("API key"), "{err}");
    assert!(!t.path().join("docs/spai/.index.json").exists());
    let dry = Invocation {
        dry_run: true,
        ..inv
    };
    assert!(reindex(&dry, &env).expect("dry run").dry_run);
}

#[test]
fn dry_run_and_read_commands_do_not_create_the_database() {
    let t = TestDir::new();
    backlog(t.path());
    let db = t.path().join("central/index.db");
    let env = Env {
        db: Some(db.clone()),
        ..Env::default()
    };
    let inv = Invocation {
        cwd: t.path().to_path_buf(),
        project: Some(t.path().to_path_buf()),
        dry_run: true,
        ..Invocation::default()
    };
    let report = reindex(&inv, &env).expect("dry run");
    assert_eq!(report.totals.records, 1);
    assert_eq!(calibrate(&inv, &env).expect("calibrate").vectors, 0);
    let listed = projects(&inv, &env).expect("projects");
    assert_eq!(
        (listed.projects.len(), listed.projects[0].with_vector),
        (1, 0)
    );
    assert!(!db.exists() && !db.parent().is_some_and(Path::exists));
}
