//! `spai dep <id> <blocker-id> [--remove]`: adds or removes a blocker
//! (`blocked_by`) of a record under the backlog lock. A self-dependency or a
//! cycle is refused (exit code 2) and nothing is written; a blocker that does
//! not exist cannot be added (exit code 1) but can be removed.

#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::shared::cmd_error::CmdError;
use crate::shared::entries::{Entry, entry_with_open};
use crate::shared::infra::projects::Project;
use crate::shared::infra::store::{Backlog, StoreError, Stored};
use crate::shared::kernel::deps::{Graph, number};
use crate::shared::kernel::naming::id_from_file_name;

pub struct Ctx<'a> {
    pub project: &'a Project,
    /// Local time `YYYY-MM-DD HH:MM:SS`.
    pub now: &'a str,
    /// Take the blocker off instead of adding it.
    pub remove: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub entry: Entry,
    /// The blocker as named in `blocked_by`.
    pub blocker: String,
    /// `add` or `remove`.
    pub action: &'static str,
    /// False when nothing had to change: nothing was written.
    pub changed: bool,
}

fn store_error(e: StoreError) -> CmdError {
    match e {
        StoreError::InvalidId(_) => CmdError::Usage(e.to_string()),
        other => CmdError::Failed(other.to_string()),
    }
}

fn id_of(s: &Stored) -> String {
    if s.record.id.is_empty() {
        id_from_file_name(&s.file_name).unwrap_or_default()
    } else {
        s.record.id.clone()
    }
}

/// `id` and `blocker` are `SPAI-007`, `spai-7` or `7`.
pub fn run(ctx: &Ctx, id: &str, blocker: &str) -> Result<Report, CmdError> {
    let backlog = Backlog::at(&ctx.project.spai_dir);
    let before = backlog.find(id).map_err(store_error)?;
    let own = number(&id_of(&before))
        .ok_or_else(|| CmdError::Failed(format!("record {id} has no id number")))?;
    let wanted =
        number(blocker).ok_or_else(|| CmdError::Usage(format!("not a record id: {blocker}")))?;
    let action = if ctx.remove { "remove" } else { "add" };
    let held = |r: &[String]| r.iter().position(|b| number(b) == Some(wanted));
    let mut refusal: Option<CmdError> = None;
    let mut named = blocker.to_string();
    let mut changed = false;
    let result = backlog.update_with(id, ctx.now, |rec, all| {
        if ctx.remove {
            let Some(at) = held(&rec.blocked_by) else {
                return Err("nothing to change".to_string());
            };
            named = rec.blocked_by.remove(at);
            changed = true;
            return Ok(());
        }
        if wanted == own {
            refusal = Some(CmdError::Usage(format!("{id} cannot be blocked by itself")));
            return Err("self-dependency".to_string());
        }
        if let Some(at) = held(&rec.blocked_by) {
            named = rec.blocked_by[at].clone();
            return Err("nothing to change".to_string());
        }
        let Some(found) = all.iter().find(|s| number(&id_of(s)) == Some(wanted)) else {
            refusal = Some(CmdError::Failed(format!("record not found: {blocker}")));
            return Err("unknown blocker".to_string());
        };
        let graph = Graph::new(all.iter().map(|s| (s.file_name.as_str(), &s.record)));
        if graph.depends_on(wanted, own) {
            refusal = Some(CmdError::Usage(format!(
                "{} by záviselo samo na sobě přes {}: cyklus odmítnut",
                id_of(&before),
                id_of(found)
            )));
            return Err("cycle".to_string());
        }
        named = id_of(found);
        rec.blocked_by.push(named.clone());
        changed = true;
        Ok(())
    });
    let stored = match result {
        Ok(s) => s,
        Err(StoreError::Edit(_)) if refusal.is_some() => {
            return Err(refusal.unwrap_or_else(|| CmdError::Failed("refused".to_string())));
        }
        Err(StoreError::Edit(_)) => before,
        Err(e) => return Err(store_error(e)),
    };
    let entry = entry_with_open(ctx.project, &stored).map_err(CmdError::Failed)?;
    Ok(Report {
        entry,
        blocker: named,
        action,
        changed,
    })
}
