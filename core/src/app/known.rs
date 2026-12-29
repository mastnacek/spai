//! The project list every command works from: cwd, pi's cache, the database
//! and the own scan, merged. The scan runs only when the stored one is older
//! than `rescanIntervalMinutes` or when asked for (`spai projects --rescan`).

use std::time::Instant;

use super::run::{Invocation, read_db, write_db};
use crate::shared::infra::db::{ScanState, ScannedRow, root_key};
use crate::shared::infra::projects::config::load;
use crate::shared::infra::projects::scan::scan;
use crate::shared::infra::projects::{Listed, Project, Stored, merge};
use crate::shared::infra::settings::Env;

/// The merged list and when the scan it rests on ran.
pub(super) struct Listing {
    pub projects: Vec<Listed>,
    pub scan: Option<ScanState>,
}

/// Seconds since the epoch.
fn now_epoch() -> i64 {
    chrono::Local::now().timestamp()
}

pub(super) fn listing(inv: &Invocation, env: &Env, rescan: bool) -> Listing {
    listing_at(inv, env, rescan, now_epoch())
}

/// `listing` at the given time (epoch seconds).
pub(super) fn listing_at(inv: &Invocation, env: &Env, rescan: bool, now: i64) -> Listing {
    let cfg = load(env.home.as_deref());
    let read = read_db(env).ok().flatten();
    let state = read.as_ref().and_then(|d| d.scan_state().ok().flatten());
    let interval = i64::try_from(cfg.interval_min.saturating_mul(60)).unwrap_or(i64::MAX);
    let fresh = state.is_some_and(|s| s.at <= now && now - s.at < interval);
    let due = !cfg.roots.is_empty() && (rescan || !fresh);
    let (rows, state, write) = if due {
        let started = Instant::now();
        let found = scan(&cfg);
        let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let rows: Vec<ScannedRow> = found
            .iter()
            .map(|f| ScannedRow {
                path: root_key(&f.root),
                name: f.name.clone(),
                source: root_key(&f.under),
            })
            .collect();
        let write = write_db(env).ok();
        if let Some(db) = &write {
            let _ = db.replace_scan(&rows, now, ms);
        }
        (rows, Some(ScanState { at: now, ms }), write)
    } else {
        let rows = read
            .as_ref()
            .and_then(|d| d.scanned_projects().ok())
            .unwrap_or_default();
        (rows, state, None)
    };
    let db = write.as_ref().or(read.as_ref());
    let db_roots = db.and_then(|d| d.record_roots().ok()).unwrap_or_default();
    let scanned: Vec<_> = rows.iter().map(|r| r.path.clone().into()).collect();
    let projects = merge(
        &inv.cwd,
        env.home.as_deref(),
        Stored {
            db_roots: &db_roots,
            scanned: &scanned,
        },
    );
    Listing {
        projects,
        scan: state,
    }
}

/// The projects without their sources.
pub(super) fn known(inv: &Invocation, env: &Env) -> Vec<Project> {
    listing(inv, env, false)
        .projects
        .into_iter()
        .map(|l| l.project)
        .collect()
}
