//! Text output for people (Czech); `--json` bypasses this.

mod check;
mod locate;
mod read;
mod renumber;
#[cfg(test)]
mod tests_show;

pub use check::check;
pub use locate::where_cmd;
pub use read::{delete, dep, list, log, ready, search, set, show, status};
pub use renumber::renumber;
use spai_core::features::{add, calibrate, projects, reindex, similar};
use spai_core::shared::capture::{Check, Match};
fn matches(label: &str, list: &[Match]) -> String {
    let mut out = String::new();
    if !list.is_empty() {
        out += &format!("{label}:\n");
    }
    for m in list {
        out += &format!(
            "  {:.2}  {} {}: {}\n        {}\n",
            m.score, m.project, m.id, m.title, m.path
        );
    }
    out
}

fn check_line(check: Check) -> &'static str {
    match check {
        Check::Vector => "kontrola podobných: podle vektorů\n",
        Check::Text => {
            "kontrola podobných: jen textová (bez vektoru) — podobný záznam s jiným zněním nemusí být nalezen\n"
        }
    }
}

pub fn add(report: &add::Report) -> String {
    let mut out = String::new();
    let shown = report.title_cs.as_deref().unwrap_or(&report.title);
    if let (true, Some(id), Some(path)) = (report.written, &report.id, &report.path) {
        out += &format!(
            "zapsáno {id} v projektu {} ({}): {shown}\n  {path}\n",
            report.project, report.project_path
        );
        if !report.pending.is_empty() {
            out += &format!("  čeká na doplnění: {}\n", report.pending.join(", "));
        }
    } else {
        out += &format!(
            "NEZAPSÁNO: podobný záznam už existuje (projekt {} ({}): {shown})\n",
            report.project, report.project_path
        );
    }
    out += check_line(report.check);
    out += &matches("duplicity", &report.duplicates);
    out += &matches("příbuzné", &report.related);
    if !report.written {
        out += "rozhodni, zda záznam přesto založit: zopakuj příkaz s --force\n";
    }
    out
}

pub fn similar(report: &similar::Report) -> String {
    let mut out = locate::header(report.project.as_ref());
    out += &format!("{}\n", report.title_cs.as_deref().unwrap_or(&report.title));
    out += check_line(report.check);
    out += &matches("duplicity", &report.duplicates);
    out += &matches("příbuzné", &report.related);
    if report.duplicates.is_empty() && report.related.is_empty() {
        out += "nic podobného nenalezeno\n";
    }
    out
}

pub fn projects(report: &projects::Report) -> String {
    let mut out = String::new();
    match (&report.scanned_at, report.scan_ms) {
        (Some(at), Some(ms)) => out += &format!("prohledáno {at} ({ms} ms)\n"),
        _ => out += "prohledání: žádné (v ~/.pi/agent/pi-projects.json nejsou roots)\n",
    }
    for p in &report.projects {
        out += &format!(
            "{:<28} {:>4} záznamů, {:>4} s vektorem  {}  [{}]\n",
            p.name,
            p.records,
            p.with_vector,
            p.path,
            p.sources.join(", ")
        );
    }
    if report.projects.is_empty() {
        out += "žádný projekt s backlogem\n";
    }
    out
}

pub fn reindex(report: &reindex::Report) -> String {
    let mut out = String::new();
    if report.dry_run {
        out += "zkouška (--dry-run): nic se nevolá ani nezapisuje\n";
    }
    for p in &report.projects {
        out += &format!(
            "{:<28} {:>4} záznamů, {:>4} s vektorem, doplnit {:>3} vektorů ({} volání), přeložit {:>3}",
            p.name, p.records, p.vectors, p.to_embed, p.embed_calls, p.to_translate
        );
        if !report.dry_run {
            out += &format!(" → vektorů {}, překladů {}", p.embedded, p.translated);
        }
        out += &format!(", souborů k úpravě {:>3}", p.to_fix);
        if !report.dry_run {
            out += &format!(
                " → doplněno title_cs {}, přeloženo do EN {}, přejmenováno {}",
                p.titles_cs, p.files_translated, p.files_retitled
            );
        }
        out += &format!(
            "; českých těl k přeložení {} ({} volání), názvů znovu {}",
            p.bodies_to_translate, p.body_calls, p.to_retranslate
        );
        if !report.dry_run {
            out += &format!(
                " → těl přeloženo {}, názvů změněno {}",
                p.bodies_cs, p.retranslated
            );
        }
        out += "\n";
        for e in &p.errors {
            out += &format!("    chyba: {e}\n");
        }
    }
    let t = &report.totals;
    out += &format!(
        "celkem: {} záznamů, {} s vektorem; doplnit {} vektorů ({} volání), přeložit {}; model {}\n",
        t.records, t.vectors, t.to_embed, t.embed_calls, t.to_translate, report.model
    );
    out += &format!(
        "české tělo: k přeložení {} ({} volání), názvů znovu {}\n",
        t.bodies_to_translate, t.body_calls, t.to_retranslate
    );
    if !report.dry_run {
        out += &format!(
            "soubory: doplněno title_cs {}, přeloženo do EN {}, přejmenováno {}; těl přeloženo {}, názvů změněno {}\n",
            t.titles_cs, t.files_translated, t.files_retitled, t.bodies_cs, t.retranslated
        );
    }
    if t.errors > 0 {
        out += &format!("chyb: {}\n", t.errors);
    }
    out
}

pub fn calibrate(report: &calibrate::Report) -> String {
    let mut out = format!(
        "model {}: {} vektorů, {} dvojic\n",
        report.model, report.vectors, report.pairs
    );
    for name in &report.skipped_projects {
        out += &format!("přeskočeno (jiný model): {name}\n");
    }
    out += "\nrozložení kosinu (krok 0,05):\n";
    for b in &report.histogram {
        out += &format!("  {:>5.2} … {:>5.2}  {}\n", b.from, b.from + 0.05, b.count);
    }
    for band in &report.bands {
        let range = match band.to {
            Some(to) => format!("{:.2}–{:.2}", band.from, to),
            None => format!("{:.2}+", band.from),
        };
        out += &format!("\npásmo {range}: {} dvojic\n", band.count);
        for e in &band.examples {
            out += &format!(
                "  {:.3}\n    {} {}: {}\n    {} {}: {}\n",
                e.score, e.a.project, e.a.id, e.a.text, e.b.project, e.b.id, e.b.text
            );
        }
    }
    out
}
