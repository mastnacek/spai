//! Text output of `spai check` (Czech).

use spai_core::features::check::{FIX_SELF, Finding, Report, Severity};

fn line(f: &Finding) -> String {
    let mark = match f.severity {
        Severity::Error => 'E',
        Severity::Warning => 'W',
    };
    let who = if f.id.is_empty() { &f.file } else { &f.id };
    let mut out = format!("{mark} {who} {}", f.message);
    if !f.id.is_empty() && !f.file.is_empty() {
        out += &format!("  [{}]", f.file);
    }
    if let Some(fix) = f.fix {
        out += &format!("  → {fix}");
    }
    out + "\n"
}

pub fn check(report: &Report) -> String {
    let mut out = String::new();
    for name in &report.projects {
        out += &format!("{name}\n");
        let own = report.findings.iter().filter(|f| &f.project == name);
        let mut any = false;
        for f in own {
            any = true;
            out += &format!("  {}", line(f));
        }
        if !any {
            out += "  v pořádku\n";
        } else {
            let own = report.findings.iter().filter(|f| &f.project == name);
            let fixable = own.filter(|f| f.fix == Some(FIX_SELF)).count();
            out += &format!("  opravitelné: {fixable}\n");
        }
    }
    for f in &report.fixed {
        out += &format!("opraveno: {} {} ({})\n", f.project, f.message, f.file);
    }
    out += &format!("chyby {}, varování {}\n", report.errors, report.warnings);
    if report.errors > 0 {
        out += "zbývají chyby (kód ukončení 4)\n";
    }
    out
}
