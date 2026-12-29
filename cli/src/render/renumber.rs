//! Text output of `spai renumber` (Czech).

use spai_core::features::renumber::Report;

pub fn renumber(report: &Report) -> String {
    if report.moves.is_empty() {
        return "žádné duplicitní ID\n".to_string();
    }
    let verb = if report.renumbered {
        "přečíslováno"
    } else {
        "přečíslovalo by se (--dry-run)"
    };
    let mut out = format!("{verb}: {}\n", report.moves.len());
    for m in &report.moves {
        out += &format!(
            "  {} {} -> {}  [{}]\n",
            m.project, m.old_id, m.new_id, m.new_file
        );
    }
    out
}
