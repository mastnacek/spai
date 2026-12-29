//! `SpaiRecord` — one SPAI file — and its markdown form.
//!
//! The writer reproduces pi-spai's `formatSpaiMarkdown` byte for byte for the
//! keys pi-spai knows; keys it does not know (`area:`, `notes_unid:`, …) are
//! kept as raw lines in their original order and written back unchanged.

mod format;
mod line;
mod parse;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_deps;
#[cfg(test)]
mod tests_foreign;
#[cfg(test)]
mod tests_line;

pub use format::format_markdown;
pub use line::{has_symbol_line, line_def, retarget_line, retitle_line, spai_line, with_spai_line};
pub use parse::parse_markdown;

use super::model::{NoteType, Status};

/// The `facets:` block of the frontmatter.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Facets {
    pub priority: Option<String>,
    pub deadline: Option<String>,
    pub project: Option<String>,
    pub project_path: Option<String>,
    /// Unknown facet lines (`  area: Notes`), raw, in file order.
    pub extra: Vec<String>,
}

impl Facets {
    pub(crate) fn is_empty(&self) -> bool {
        self.priority.is_none()
            && self.deadline.is_none()
            && self.project.is_none()
            && self.project_path.is_none()
            && self.extra.is_empty()
    }

    /// Value of an unknown facet key (`database_path`, `area`, …).
    pub fn extra_value(&self, key: &str) -> Option<&str> {
        raw_value(&self.extra, key)
    }
}

/// One SPAI record as stored in `docs/spai/<date>-<id>-<slug>.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaiRecord {
    /// `SPAI-NNN`; empty when the file has no `# SPAI-NNN: …` header.
    pub id: String,
    pub kind: NoteType,
    pub status: Status,
    /// `spai_symbol`; empty for `# ` captures (the key is then omitted).
    pub symbol: String,
    /// Canonical (English) title.
    pub title: String,
    /// `YYYY-MM-DD HH:MM:SS`, as written; the kernel reads no clock.
    pub timestamp: String,
    /// `source:` (`pi-spai`, `lotus-notes-test`, …).
    pub source: Option<String>,
    pub tags: Vec<String>,
    pub facets: Facets,
    /// Language of the canonical text (`en`).
    pub lang: Option<String>,
    /// Czech title for display.
    pub title_cs: Option<String>,
    /// Work still to do offline: `translate`, `embed`.
    pub pending: Vec<String>,
    /// Ids of records of the same backlog that block this one (`blocked_by`).
    pub blocked_by: Vec<String>,
    /// Unknown top-level frontmatter keys: raw lines, with their continuation
    /// lines, in file order.
    pub extra: Vec<String>,
    /// Text after the `# SPAI-NNN: …` header, trimmed, with `\n` line ends.
    pub body: String,
    /// The file used `\r\n`; written back the same way.
    pub crlf: bool,
}

impl SpaiRecord {
    /// Empty record with the given id and title; `\n` line ends.
    pub fn new(id: &str, title: &str) -> Self {
        SpaiRecord {
            id: id.to_string(),
            kind: NoteType::Note,
            status: Status::Note,
            symbol: String::new(),
            title: title.to_string(),
            timestamp: String::new(),
            source: None,
            tags: Vec::new(),
            facets: Facets::default(),
            lang: None,
            title_cs: None,
            pending: Vec::new(),
            blocked_by: Vec::new(),
            extra: Vec::new(),
            body: String::new(),
            crlf: false,
        }
    }

    /// Value of an unknown top-level key.
    pub fn extra_value(&self, key: &str) -> Option<&str> {
        raw_value(&self.extra, key)
    }
}

/// Value of the raw line `key: value` (key at the line start or indented).
fn raw_value<'a>(lines: &'a [String], key: &str) -> Option<&'a str> {
    lines.iter().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim() == key).then(|| v.trim())
    })
}
