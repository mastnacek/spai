//! [`SpaiRecord`] → markdown (`formatSpaiMarkdown` of pi-spai).

use super::SpaiRecord;

/// Serializes a record. Key order: `type`, `title`, `timestamp`, `status`,
/// `source`, `tags`, `facets`, `spai_symbol`, `lang`, `title_cs`, `pending`,
/// `blocked_by`, then the unknown keys. Line ends follow `record.crlf`.
pub fn format_markdown(r: &SpaiRecord) -> String {
    let mut lines: Vec<String> = vec![
        "---".into(),
        format!("type: {}", r.kind.as_str()),
        format!("title: \"{}\"", escape(&r.title)),
        format!("timestamp: {}", r.timestamp),
        format!("status: {}", r.status.as_str()),
    ];
    if let Some(source) = &r.source {
        lines.push(format!("source: {source}"));
    }
    if !r.tags.is_empty() {
        lines.push(format!("tags: [{}]", r.tags.join(", ")));
    }
    if !r.facets.is_empty() {
        lines.push("facets:".into());
        let f = &r.facets;
        for (key, value) in [
            ("priority", &f.priority),
            ("deadline", &f.deadline),
            ("project", &f.project),
            ("project_path", &f.project_path),
        ] {
            if let Some(v) = value {
                lines.push(format!("  {key}: {v}"));
            }
        }
        lines.extend(f.extra.iter().cloned());
    }
    if !r.symbol.is_empty() {
        lines.push(format!("spai_symbol: '{}'", r.symbol));
    }
    if let Some(lang) = &r.lang {
        lines.push(format!("lang: {lang}"));
    }
    if let Some(cs) = &r.title_cs {
        lines.push(format!("title_cs: \"{}\"", escape(cs)));
    }
    if !r.pending.is_empty() {
        lines.push(format!("pending: [{}]", r.pending.join(", ")));
    }
    if !r.blocked_by.is_empty() {
        lines.push(format!("blocked_by: [{}]", r.blocked_by.join(", ")));
    }
    lines.extend(r.extra.iter().cloned());
    lines.push("---".into());
    lines.push(String::new());
    lines.push(if r.id.is_empty() {
        format!("# {}", r.title)
    } else {
        format!("# {}: {}", r.id, r.title)
    });
    lines.push(String::new());
    lines.push(r.body.trim_end().replace("\r\n", "\n"));

    let eol = if r.crlf { "\r\n" } else { "\n" };
    let mut out = lines.join("\n").replace('\n', eol);
    out.push_str(eol);
    out
}

/// Escapes a YAML double-quoted scalar (backslash first, then the quote).
fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}
