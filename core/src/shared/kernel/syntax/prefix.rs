//! SPAI prefix table and first-line parsing (`parseSpai` of pi-spai).

use super::meta::parse_inline_meta;
use super::text::trim;
use crate::shared::kernel::model::{NoteType, Status};

/// Title of an empty or whitespace-only text (as in pi-spai).
pub const EMPTY_NOTE_TITLE: &str = "Prázdná poznámka";
/// Title when nothing is left after the metadata is removed (as in pi-spai).
pub const NEW_ITEM_TITLE: &str = "Nová položka";

/// One row of the prefix table.
#[derive(Debug, PartialEq, Eq)]
pub struct PrefixDef {
    /// Literal line start including the trailing space, e.g. `"/. "`.
    pub prefix: &'static str,
    /// Value of `spai_symbol` in frontmatter (empty for `# `).
    pub symbol: &'static str,
    pub note_type: NoteType,
    pub status: Status,
}

const fn def(
    prefix: &'static str,
    symbol: &'static str,
    note_type: NoteType,
    status: Status,
) -> PrefixDef {
    PrefixDef {
        prefix,
        symbol,
        note_type,
        status,
    }
}

/// The ten prefixes in order of precedence: `/. ` is tested before `/ `.
pub static PREFIXES: [PrefixDef; 10] = [
    def("/. ", "/.", NoteType::Todo, Status::Waiting),
    def(". ", ".", NoteType::Todo, Status::Todo),
    def("/ ", "/", NoteType::Todo, Status::Working),
    def("x ", "x", NoteType::Todo, Status::Done),
    def("X ", "x", NoteType::Todo, Status::Done),
    def("z ", "z", NoteType::Todo, Status::Cancelled),
    def("Z ", "z", NoteType::Todo, Status::Cancelled),
    def("- ", "-", NoteType::Note, Status::Note),
    def("? ", "?", NoteType::Idea, Status::Idea),
    def("# ", "", NoteType::Note, Status::Inbox),
];

/// First table row whose prefix `line` starts with.
pub fn match_prefix(line: &str) -> Option<&'static PrefixDef> {
    PREFIXES.iter().find(|d| line.starts_with(d.prefix))
}

/// The prefix row that sets `status` (`None` for a status SPAI has no prefix for).
pub fn def_for_status(status: &Status) -> Option<&'static PrefixDef> {
    PREFIXES.iter().find(|d| &d.status == status)
}

/// `line` without its SPAI prefix, if it has one.
pub fn strip_prefix(line: &str) -> &str {
    match match_prefix(line) {
        Some(d) => &line[d.prefix.len()..],
        None => line,
    }
}

/// What the first non-empty line of a text says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSpai {
    pub note_type: NoteType,
    pub status: Status,
    pub symbol: String,
    pub title: String,
    /// Index of the first non-empty line; `None` for an empty text.
    pub first_line_index: Option<usize>,
}

/// Type, status, symbol and cleaned title of a raw SPAI text.
///
/// Leading metadata before the prefix is tolerated (`@pi-spai . Fix bug`).
/// `manual_type` overrides the type from the prefix. `current_year` completes
/// `@DD.MM.` while the metadata is stripped from the title.
pub fn parse_spai(text: &str, manual_type: Option<NoteType>, current_year: i32) -> ParsedSpai {
    let lines: Vec<&str> = text.split('\n').collect();
    let Some(idx) = lines.iter().position(|l| !trim(l).is_empty()) else {
        return ParsedSpai {
            note_type: manual_type.unwrap_or(NoteType::Note),
            status: Status::Inbox,
            symbol: String::new(),
            title: EMPTY_NOTE_TITLE.to_string(),
            first_line_index: None,
        };
    };
    let raw = lines[idx];
    let clean = parse_inline_meta(raw, current_year).clean_body;
    let clean = trim(&clean);
    let prefix = match_prefix(clean).or_else(|| match_prefix(raw));

    let note_type = manual_type
        .or_else(|| prefix.map(|d| d.note_type.clone()))
        .unwrap_or(NoteType::Note);
    let status = match prefix {
        Some(d) => d.status.clone(),
        None if note_type == NoteType::Todo => Status::Todo,
        None => Status::Note,
    };
    let symbol = prefix.map_or("", |d| d.symbol).to_string();

    let title = match prefix {
        Some(d) if clean.starts_with(d.prefix) => trim(&clean[d.prefix.len()..]),
        Some(d) => trim(&raw[d.prefix.len()..]),
        None if !clean.is_empty() => clean,
        None => trim(raw),
    };
    let title = title.strip_prefix("# ").map_or(title, trim);
    let title = parse_inline_meta(title, current_year).clean_body;
    let title = if title.is_empty() {
        NEW_ITEM_TITLE.to_string()
    } else {
        title
    };

    ParsedSpai {
        note_type,
        status,
        symbol,
        title,
        first_line_index: Some(idx),
    }
}
