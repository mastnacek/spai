//! SPAI syntax: prefix table, inline metadata and the plan checklist.
//!
//! Exact contract: pi-spai `skills/spai-tasks/references/syntax.md` and
//! `src/spai.ts`. Where the two disagree the code wins — notably
//! [`parse_inline_meta`] extracts priority, deadline, project, tags in this order.

mod meta;
mod plan;
mod prefix;
mod text;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_meta;

pub use meta::{
    InlineMeta, extract_deadline, extract_priority, extract_project, extract_tags,
    parse_inline_meta, project_leaf,
};
pub use plan::{Subtask, parse_subtasks, progress};
pub use prefix::{
    EMPTY_NOTE_TITLE, NEW_ITEM_TITLE, PREFIXES, ParsedSpai, PrefixDef, def_for_status,
    match_prefix, parse_spai, strip_prefix,
};
