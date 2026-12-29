//! The project list through the app layer: scan roots from `pi-projects.json`,
//! the stored scan, `--rescan`, projects known only to the database.

use std::fs;
use std::path::Path;

use super::known::listing_at;
use super::run::select;
use super::*;
use crate::shared::infra::db::{Db, RecordMeta, root_key};
use crate::shared::infra::settings::Env;
use crate::shared::infra::store::testdir::TestDir;
use crate::shared::kernel::record::SpaiRecord;

fn backlog(root: &Path) {
    fs::create_dir_all(root.join("docs/spai")).expect("mkdir");
    fs::write(root.join("docs/spai/1.md"), "x").expect("write");
}

struct Fx {
    t: TestDir,
    env: Env,
    inv: Invocation,
}

fn fx(interval: u64) -> Fx {
    let t = TestDir::new();
    let (home, root, work) = (
        t.path().join("home"),
        t.path().join("root"),
        t.path().join("work"),
    );
    fs::create_dir_all(home.join(".pi/agent")).expect("mkdir");
    fs::create_dir_all(&work).expect("work");
    fs::write(
        home.join(".pi/agent/pi-projects.json"),
        format!(
            r#"{{"roots":["{}"],"rescanIntervalMinutes":{interval}}}"#,
            root_key(&root)
        ),
    )
    .expect("config");
    backlog(&root.join("first"));
    let env = Env {
        home: Some(home),
        db: Some(t.path().join("central/index.db")),
        ..Env::default()
    };
    let inv = Invocation {
        cwd: work,
        ..Invocation::default()
    };
    Fx { t, env, inv }
}

fn names(fx: &Fx, rescan: bool) -> Vec<String> {
    let inv = Invocation {
        rescan,
        ..fx.inv.clone()
    };
    projects(&inv, &fx.env)
        .expect("projects")
        .projects
        .into_iter()
        .map(|r| r.name)
        .collect()
}

#[test]
fn scan_result_is_reused_within_the_interval_and_refreshed_by_rescan() {
    let fx = fx(30);
    assert_eq!(names(&fx, false), ["first"]);
    backlog(&fx.t.path().join("root/second"));
    assert_eq!(names(&fx, false), ["first"], "stored scan is reused");
    assert_eq!(names(&fx, true), ["first", "second"]);
    assert_eq!(names(&fx, false), ["first", "second"], "rescan was stored");
    let report = projects(&fx.inv, &fx.env).expect("projects");
    assert!(report.scanned_at.is_some() && report.scan_ms.is_some());
    assert_eq!(report.projects[0].sources, ["scan"]);
}

#[test]
fn stale_scan_is_repeated_after_the_interval() {
    let fx = fx(30);
    let t0 = 1_000_000;
    let count = |now| listing_at(&fx.inv, &fx.env, false, now).projects.len();
    assert_eq!(count(t0), 1);
    backlog(&fx.t.path().join("root/second"));
    assert_eq!(count(t0 + 29 * 60), 1, "inside the interval");
    assert_eq!(count(t0 + 30 * 60), 2, "interval passed");
}

#[test]
fn project_known_only_to_the_database_is_listed_and_found_by_name() {
    let fx = fx(30);
    let other = fx.t.path().join("elsewhere/dbonly");
    backlog(&other);
    let db = Db::open(fx.env.db.as_deref().expect("db path")).expect("db");
    let meta = RecordMeta {
        project_root: &root_key(&other),
        file: "1.md",
        title_en: None,
        text_hash: "h",
        file_mtime: 1,
        updated_at: "2026-11-20 10:00:00",
    };
    db.upsert_record(&meta, &SpaiRecord::new("SPAI-001", "x"))
        .expect("record");
    drop(db);
    let report = projects(&fx.inv, &fx.env).expect("projects");
    let row = report
        .projects
        .iter()
        .find(|r| r.name == "dbonly")
        .expect("listed");
    assert_eq!(row.sources, ["db"]);
    let by_name = Invocation {
        project: Some("DBONLY".into()),
        ..fx.inv.clone()
    };
    let picked = select(&by_name, &fx.env).expect("by name");
    assert_eq!(root_key(&picked[0].root), root_key(&other));
}

#[test]
fn no_roots_means_no_scan_and_no_database() {
    let t = TestDir::new();
    let db = t.path().join("central/index.db");
    let env = Env {
        home: Some(t.path().join("home")),
        db: Some(db.clone()),
        ..Env::default()
    };
    let inv = Invocation {
        cwd: t.path().to_path_buf(),
        rescan: true,
        ..Invocation::default()
    };
    let report = projects(&inv, &env).expect("projects");
    assert!(report.projects.is_empty());
    assert_eq!((report.scanned_at, report.scan_ms), (None, None));
    assert!(!db.exists());
}
