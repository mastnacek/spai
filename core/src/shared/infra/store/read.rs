//! Reading the backlog: listing and finding records.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::{Result, StoreError, Stored, io};
use crate::shared::kernel::naming::id_from_file_name;
use crate::shared::kernel::record::parse_markdown;

/// Result of [`list`]: readable records and the files that were not.
#[derive(Debug, Default)]
pub struct Listing {
    pub records: Vec<Stored>,
    /// File and the reason it could not be read.
    pub errors: Vec<(PathBuf, String)>,
}

/// Names of record files (`*.md`, not starting with a dot), sorted. A missing
/// folder is an empty backlog.
pub(super) fn record_names(dir: &Path) -> Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io(dir, e)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| io(dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_file = entry.file_type().is_ok_and(|t| t.is_file());
        if is_file && !name.starts_with('.') && name.ends_with(".md") {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

pub(super) fn list(dir: &Path) -> Result<Listing> {
    let mut listing = Listing::default();
    for name in record_names(dir)? {
        let path = dir.join(&name);
        match read_file(&path) {
            Ok(text) => listing.records.push(Stored {
                record: parse_markdown(&text),
                path,
                file_name: name,
            }),
            Err(reason) => listing.errors.push((path, reason)),
        }
    }
    Ok(listing)
}

fn read_file(path: &Path) -> std::result::Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|_| "not valid UTF-8".to_string())
}

/// Number in `SPAI-7`, `spai-007` or `7`; `None` for anything else.
fn id_number(arg: &str) -> Option<u64> {
    let digits = match arg.get(..5) {
        Some(head) if head.eq_ignore_ascii_case("SPAI-") => &arg[5..],
        _ => arg,
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Number of the id in a file name.
pub(super) fn name_number(name: &str) -> Option<u64> {
    id_from_file_name(name).and_then(|id| id_number(&id))
}

pub(super) fn find(dir: &Path, id_or_path: &str) -> Result<Stored> {
    if let Some(n) = id_number(id_or_path) {
        return find_by_number(dir, n, id_or_path);
    }
    if id_or_path.to_ascii_lowercase().ends_with(".md") {
        return find_by_path(dir, id_or_path);
    }
    Err(StoreError::InvalidId(id_or_path.to_string()))
}

fn find_by_number(dir: &Path, n: u64, arg: &str) -> Result<Stored> {
    let matching: Vec<String> = record_names(dir)?
        .into_iter()
        .filter(|name| name_number(name) == Some(n))
        .collect();
    match matching.as_slice() {
        [] => Err(StoreError::NotFound(arg.to_string())),
        [one] => load(dir, one),
        _ => Err(StoreError::Ambiguous {
            id: format!("SPAI-{n:03}"),
            files: matching.iter().map(|m| dir.join(m)).collect(),
        }),
    }
}

/// Exact file path; it must be a record file directly inside the backlog.
fn find_by_path(dir: &Path, arg: &str) -> Result<Stored> {
    let given = Path::new(arg);
    let candidate = if given.is_absolute() || given.components().count() > 1 {
        given.to_path_buf()
    } else {
        dir.join(given)
    };
    let invalid = || StoreError::InvalidId(arg.to_string());
    let file = candidate.canonicalize().map_err(|e| match e.kind() {
        ErrorKind::NotFound => StoreError::NotFound(arg.to_string()),
        _ => io(&candidate, e),
    })?;
    let root = dir.canonicalize().map_err(|e| io(dir, e))?;
    if file.parent() != Some(root.as_path()) {
        return Err(invalid());
    }
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(invalid)?;
    if name.starts_with('.') || !file.is_file() {
        return Err(invalid());
    }
    load(dir, &name)
}

fn load(dir: &Path, name: &str) -> Result<Stored> {
    let path = dir.join(name);
    let bytes = fs::read(&path).map_err(|e| io(&path, e))?;
    let text = String::from_utf8(bytes).map_err(|_| {
        io(
            &path,
            std::io::Error::new(ErrorKind::InvalidData, "not valid UTF-8"),
        )
    })?;
    Ok(Stored {
        record: parse_markdown(&text),
        path,
        file_name: name.to_string(),
    })
}
