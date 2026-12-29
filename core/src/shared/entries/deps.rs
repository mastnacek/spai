//! Open blockers of the entries (`blocked_by` against the status of the others).

use super::Entry;
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, Listing, Stored};
use crate::shared::kernel::deps::Graph;

fn graph(listing: &Listing) -> Graph {
    Graph::new(
        listing
            .records
            .iter()
            .map(|s| (s.file_name.as_str(), &s.record)),
    )
}

/// Sets `open_blockers` of the entries of one backlog; a blocker without a
/// record counts as resolved and comes back as a warning.
pub(super) fn annotate(listing: &Listing, entries: &mut [Entry]) -> Vec<String> {
    let graph = graph(listing);
    let mut warnings = Vec::new();
    for e in entries {
        let b = graph.blockers(&e.blocked_by);
        warnings.extend(b.missing.iter().map(|m| {
            format!(
                "{} {}: blocker {m} does not exist, counted as resolved",
                e.project, e.id
            )
        }));
        e.open_blockers = Some(b.open);
    }
    warnings
}

/// The entry of `stored` with its open blockers, read from its backlog.
pub fn entry_with_open(project: &Project, stored: &Stored) -> Result<Entry, String> {
    let listing = Backlog::at(&project.spai_dir)
        .list()
        .map_err(|e| e.to_string())?;
    let mut entry = Entry::of(project, stored);
    let open = graph(&listing).blockers(&entry.blocked_by).open;
    entry.open_blockers = Some(open);
    Ok(entry)
}
