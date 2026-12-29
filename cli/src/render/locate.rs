//! Text output of `spai where` and the project header of other commands (Czech).

use spai_core::features::where_cmd;
use spai_core::shared::infra::projects::Scope;

/// `projekt: name (path)` line, empty when the command spans all projects.
pub fn header(scope: Option<&Scope>) -> String {
    scope.map_or_else(String::new, |s| {
        format!("projekt: {} ({})\n", s.name, s.path)
    })
}

pub fn where_cmd(report: &where_cmd::Report) -> String {
    let why = match report.reason {
        "explicit" => "zadáno přes --project",
        "nearest-backlog" => "nejbližší backlog",
        "git-root" => "kořen gitu, projekt nemá backlog",
        _ => "pracovní složka, nad ní není git ani backlog",
    };
    let mut out = format!(
        "projekt: {} ({})\nproč: {why}\n",
        report.project, report.path
    );
    if let Some(from) = &report.worktree_from {
        out += &format!("worktree {from} mapován na hlavní repo\n");
    }
    match &report.backlog {
        Some(b) => out += &format!("backlog: {b}\n"),
        None => out += "projekt nemá backlog (vznikne při prvním add)\n",
    }
    out
}
