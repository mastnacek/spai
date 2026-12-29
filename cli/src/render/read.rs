//! Text output of the reading and changing commands (Czech).

use spai_core::features::{delete, dep, list, log, ready, search, set, show, status};
use spai_core::shared::capture::Check;
use spai_core::shared::entries::Entry;

use super::locate::header;

fn symbol(e: &Entry) -> &str {
    if e.symbol.is_empty() { "#" } else { &e.symbol }
}

fn steps(e: &Entry) -> String {
    e.steps
        .map_or_else(String::new, |s| format!("  {}/{}", s.done, s.total))
}

fn tags(e: &Entry) -> String {
    if e.tags.is_empty() {
        String::new()
    } else {
        format!("  :{}:", e.tags.join(":"))
    }
}

/// `blocked by SPAI-003, SPAI-004` for the open blockers; empty without any.
fn blocked(e: &Entry) -> String {
    match e.open_blockers.as_deref() {
        Some(open) if !open.is_empty() => format!("  blocked by {}", open.join(", ")),
        _ => String::new(),
    }
}

fn rows(all: bool, entries: &[Entry]) -> String {
    let mut out = String::new();
    for e in entries {
        let project = if all {
            format!("{:<16} ", e.project)
        } else {
            String::new()
        };
        out += &format!(
            "{:<2} {project}{:<9} {}{}{}{}\n",
            symbol(e),
            e.id,
            e.shown(),
            tags(e),
            steps(e),
            blocked(e)
        );
    }
    out
}

pub fn list(report: &list::Report) -> String {
    let mut out = header(report.project.as_ref()) + &rows(report.all, &report.entries);
    if report.entries.is_empty() {
        out += "žádné záznamy\n";
    }
    out += &format!("celkem: {}\n", report.entries.len());
    out
}

pub fn ready(report: &ready::Report) -> String {
    let mut out = header(report.project.as_ref()) + &rows(report.all, &report.entries);
    if report.entries.is_empty() {
        out += "nic připraveného\n";
    }
    out += &format!("celkem: {}\n", report.entries.len());
    out
}

pub fn dep(report: &dep::Report) -> String {
    let e = &report.entry;
    let line = match (report.action, report.changed) {
        ("remove", true) => format!("{} už nečeká na {}", e.id, report.blocker),
        ("remove", false) => format!("{} nečekal na {}, beze změny", e.id, report.blocker),
        (_, true) => format!("{} čeká na {}", e.id, report.blocker),
        (_, false) => format!("{} už čeká na {}, beze změny", e.id, report.blocker),
    };
    let mut out = format!("{line} ({})\n", e.shown());
    let open = blocked(e);
    if !open.is_empty() {
        out += &format!("{}\n", open.trim_start());
    }
    out
}

pub fn show(report: &show::Report) -> String {
    let e = &report.entry;
    let czech = if report.english {
        None
    } else {
        report.fresh_body_cs()
    };
    let title = if report.english {
        e.title.as_str()
    } else {
        e.shown()
    };
    let note = if czech.is_some() || (!report.english && e.title_cs.is_some()) {
        " (překlad)"
    } else {
        ""
    };
    let mut out = format!("{}  {title}{note}\n", e.id);
    out += &format!("stav: {} ({})\n", e.status, symbol(e));
    out += &format!("projekt: {}\nčas: {}\n", e.project, e.timestamp);
    if !e.tags.is_empty() {
        out += &format!("štítky: {}\n", e.tags.join(", "));
    }
    if let Some(p) = &e.priority {
        out += &format!("priorita: {p}\n");
    }
    if let Some(d) = &e.deadline {
        out += &format!("termín: {d}\n");
    }
    let open = blocked(e);
    if !open.is_empty() {
        out += &format!("{}\n", open.trim_start());
    }
    if let Some(ev) = &report.done_evidence {
        out += &format!("důkaz hotovo: {ev}\n");
    }
    out += &format!("cesta: {}\n", e.path);
    let body = czech.unwrap_or(&report.body);
    if !body.is_empty() {
        out += &format!("\n{body}\n");
    }
    out
}

pub fn set(report: &set::Report) -> String {
    let e = &report.entry;
    if report.changed {
        format!("{} ({}): {} → {}\n", e.id, e.shown(), report.from, e.status)
    } else {
        format!("{} už má stav {}, beze změny\n", e.id, e.status)
    }
}

pub fn log(report: &log::Report) -> String {
    let e = &report.entry;
    let l = &report.logged;
    format!(
        "{} ({}): zapsáno do logu {} ({}) {}\n",
        e.id,
        e.shown(),
        l.time,
        l.source,
        l.text
    )
}

pub fn delete(report: &delete::Report) -> String {
    let verb = if report.deleted {
        "smazáno"
    } else {
        "smazalo by se (--dry-run)"
    };
    format!(
        "{verb} {} @{} — {}\n  {}\n",
        report.id,
        report.project,
        report.shown(),
        report.path
    )
}

fn counts(c: &status::Counts) -> String {
    let parts: Vec<String> = c
        .by_status
        .iter()
        .map(|s| format!("{} {}", s.status, s.count))
        .collect();
    let mut out = format!("{}: {} záznamů", c.name, c.total);
    if !parts.is_empty() {
        out += &format!(" — {}", parts.join(", "));
    }
    if let Some(s) = c.steps {
        out += &format!("; kroky plánu {}/{}", s.done, s.total);
    }
    out + "\n"
}

pub fn status(report: &status::Report) -> String {
    if !report.all {
        return report.projects.first().map_or_else(
            || counts(&report.total),
            |c| format!("projekt: {} ({})\n{}", c.name, c.path, counts(c)),
        );
    }
    let mut out: String = report.projects.iter().map(counts).collect();
    out += &counts(&report.total);
    out
}

pub fn search(report: &search::Report) -> String {
    let mut out = match report.check {
        Check::Vector => "hledání: podle významu i slov\n".to_string(),
        Check::Text => "hledání: jen podle slov (bez vektoru)\n".to_string(),
    };
    for h in &report.results {
        let shown = h.title_cs.as_deref().unwrap_or(&h.title);
        let sim = h
            .similarity
            .map_or_else(String::new, |s| format!("  kosinus {s:.2}"));
        out += &format!(
            "{:.4}  {:<6}  {} {} [{}]: {shown}{sim}\n        {}\n",
            h.score,
            format!("{:?}", h.source).to_lowercase(),
            h.project,
            h.id,
            h.status,
            h.path
        );
    }
    if report.results.is_empty() {
        out += "nic nenalezeno\n";
    }
    out
}
