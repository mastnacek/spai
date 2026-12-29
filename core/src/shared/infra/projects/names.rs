//! Project names: a name two projects share gets its parent folder
//! (`plugins (pi)`), and a name typed by the user finds its project.

use std::collections::HashMap;
use std::path::Path;

use super::{Listed, Project};

fn parent_of(root: &Path) -> Option<String> {
    let name = root.parent()?.file_name()?;
    Some(name.to_string_lossy().into_owned())
}

/// Gives every project whose name another one has too the name
/// `<name> (<parent folder>)`. Names that stay equal (same parent folder) are
/// left as they are.
pub(super) fn make_unique(list: &mut [Listed]) {
    let mut count: HashMap<String, usize> = HashMap::new();
    for l in list.iter() {
        *count.entry(l.project.name.to_lowercase()).or_default() += 1;
    }
    for l in list.iter_mut() {
        if count[&l.project.name.to_lowercase()] > 1
            && let Some(parent) = parent_of(&l.project.root)
        {
            l.project.name = format!("{} ({parent})", l.project.name);
        }
    }
}

/// The name without the ` (parent)` suffix.
fn bare(name: &str) -> &str {
    match name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")) {
        Some((head, _)) if !head.is_empty() => head,
        _ => name,
    }
}

/// The project called `wanted` (any case): the exact name first, else the bare
/// name. `Ok(None)` when none has it; `Err` (a message listing the paths) when
/// several have.
pub fn find_by_name<'a>(
    projects: &'a [Project],
    wanted: &str,
) -> Result<Option<&'a Project>, String> {
    let exact: Vec<&Project> = projects
        .iter()
        .filter(|p| p.name.eq_ignore_ascii_case(wanted))
        .collect();
    let hits = if exact.is_empty() {
        projects
            .iter()
            .filter(|p| bare(&p.name).eq_ignore_ascii_case(wanted))
            .collect()
    } else {
        exact
    };
    match hits.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one)),
        many => {
            let paths: Vec<String> = many
                .iter()
                .map(|p| format!("{} ({})", p.name, p.root.display()))
                .collect();
            Err(format!(
                "project name `{wanted}` is ambiguous; use the full name or --project <folder>: {}",
                paths.join("; ")
            ))
        }
    }
}
