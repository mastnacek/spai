//! `spai list`: the records of one backlog, or of every project with `--all`,
//! newest first, optionally by status and tag.

#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::shared::cmd_error::CmdError;
use crate::shared::entries::{Entry, load};
use crate::shared::infra::projects::{Project, Scope};
use crate::shared::kernel::model::Status;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Records of every project, so the output names the project.
    /// The project the command worked on (filled by the app; `None` with `--all`).
    pub project: Option<Scope>,
    pub all: bool,
    pub entries: Vec<Entry>,
    /// Messages for stderr.
    #[serde(skip)]
    pub warnings: Vec<String>,
}

/// The status named on the command line, for filtering.
pub fn parse_status(arg: &str) -> Result<Status, CmdError> {
    Status::from_arg(arg).ok_or_else(|| {
        CmdError::Usage(format!(
            "unknown status \"{arg}\": use todo, working, waiting, done, cancelled, idea, note, \
             inbox or a symbol (. / /. x z ? - #)"
        ))
    })
}

pub fn run(
    projects: &[Project],
    all: bool,
    status: Option<&str>,
    tag: Option<&str>,
) -> Result<Report, CmdError> {
    let wanted = status.map(parse_status).transpose()?;
    let (mut entries, warnings) = load(projects);
    entries.retain(|e| {
        wanted.as_ref().is_none_or(|s| e.status == s.as_str())
            && tag.is_none_or(|t| e.tags.iter().any(|x| x.eq_ignore_ascii_case(t)))
    });
    Ok(Report {
        all,
        project: None,
        entries,
        warnings,
    })
}
