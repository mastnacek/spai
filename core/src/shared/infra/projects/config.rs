//! Scan settings from `<home>/.pi/agent/pi-projects.json` (the file pi-projects
//! writes): `roots`, `maxDepth`, `excludedPaths`, `rescanIntervalMinutes`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

pub const DEFAULT_DEPTH: usize = 5;
pub const DEFAULT_INTERVAL_MIN: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanConfig {
    /// Folders to search; none means no own scan.
    pub roots: Vec<PathBuf>,
    pub max_depth: usize,
    pub excluded: Vec<PathBuf>,
    pub interval_min: u64,
}

impl Default for ScanConfig {
    fn default() -> Self {
        ScanConfig {
            roots: Vec::new(),
            max_depth: DEFAULT_DEPTH,
            excluded: Vec::new(),
            interval_min: DEFAULT_INTERVAL_MIN,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Raw {
    roots: Vec<String>,
    excluded_paths: Vec<String>,
    max_depth: Option<usize>,
    rescan_interval_minutes: Option<u64>,
}

/// The settings; a missing or unreadable file gives the defaults.
pub fn load(home: Option<&Path>) -> ScanConfig {
    let raw = home
        .map(|h| h.join(".pi/agent/pi-projects.json"))
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Raw>(&t).ok())
        .unwrap_or_default();
    ScanConfig {
        roots: raw.roots.into_iter().map(PathBuf::from).collect(),
        max_depth: raw.max_depth.unwrap_or(DEFAULT_DEPTH),
        excluded: raw.excluded_paths.into_iter().map(PathBuf::from).collect(),
        interval_min: raw.rescan_interval_minutes.unwrap_or(DEFAULT_INTERVAL_MIN),
    }
}
