//! Markdown → [`SpaiRecord`].

use super::{Facets, SpaiRecord};
use crate::shared::kernel::model::{NoteType, Status};

/// Parses a SPAI markdown file. Tolerant: a file without frontmatter or header
/// still gives a record (empty id, whole text as body).
///
/// Frontmatter ends at the first line that is exactly `---`. Known keys are
/// parsed, everything else is kept raw in `extra` / `facets.extra`. Tags come
/// from the frontmatter only (inline `:tags:` of the body stay in the body).
pub fn parse_markdown(content: &str) -> SpaiRecord {
    let crlf = content.starts_with("---\r\n");
    let (yaml, rest) = split_frontmatter(content);
    let mut rec = SpaiRecord::new("", "");
    rec.crlf = crlf;
    if let Some(yaml) = yaml {
        parse_yaml(yaml, &mut rec);
    }
    let rest = rest.replace("\r\n", "\n");
    let (id, header_title, body) = split_header(&rest);
    rec.id = id;
    if rec.title.is_empty() {
        rec.title = header_title;
    }
    rec.body = body;
    rec
}

fn split_frontmatter(content: &str) -> (Option<&str>, &str) {
    let Some(rest) = content
        .strip_prefix("---\r\n")
        .or_else(|| content.strip_prefix("---\n"))
    else {
        return (None, content);
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']).trim() == "---" {
            return (Some(&rest[..offset]), &rest[offset + line.len()..]);
        }
        offset += line.len();
    }
    (None, content)
}

/// `# SPAI-NNN: Title` or `# Title` on the first non-blank line → (id, title,
/// body after the header). No header: the text is the body.
fn split_header(text: &str) -> (String, String, String) {
    let text = text.trim_start_matches(['\n', ' ', '\t']);
    let (first, after) = text.split_once('\n').unwrap_or((text, ""));
    let Some(h) = first.strip_prefix('#').filter(|h| !h.starts_with('#')) else {
        return (String::new(), String::new(), text.trim_end().to_string());
    };
    let h = h.trim_start();
    let body = after.trim_start_matches('\n').trim_end().to_string();
    if let Some(n) = h
        .strip_prefix("SPAI-")
        .map(|r| r.bytes().take_while(u8::is_ascii_digit).count())
        && n > 0
        && let Some(title) = h[5 + n..].strip_prefix(':')
    {
        return (
            format!("SPAI-{}", &h[5..5 + n]),
            title.trim().to_string(),
            body,
        );
    }
    let title = h.strip_prefix(':').unwrap_or(h);
    (String::new(), title.trim().to_string(), body)
}

/// Which multi-line key the continuation lines belong to.
enum Block {
    None,
    Facets,
    Tags,
    Blocked,
    Extra,
}

fn parse_yaml(yaml: &str, rec: &mut SpaiRecord) {
    let mut block = Block::None;
    for line in yaml.lines() {
        let indented = line.starts_with([' ', '\t']);
        let item =
            matches!(block, Block::Tags | Block::Blocked) && line.trim_start().starts_with("- ");
        if indented || item {
            match block {
                Block::Facets => facet_line(line, &mut rec.facets),
                Block::Tags => {
                    let tag = unquote(line.trim().trim_start_matches("- ").trim());
                    if !tag.is_empty() {
                        rec.tags.push(tag.to_string());
                    }
                }
                Block::Blocked => {
                    let id = unquote(line.trim().trim_start_matches("- ").trim());
                    if !id.is_empty() {
                        rec.blocked_by.push(id.to_string());
                    }
                }
                Block::Extra => rec.extra.push(line.to_string()),
                Block::None => {}
            }
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            rec.extra.push(line.to_string());
            block = Block::Extra;
            continue;
        };
        block = Block::None;
        let value = value.trim();
        match key.trim() {
            "type" => rec.kind = NoteType::parse(unquote(value)),
            "status" => rec.status = Status::parse(unquote(value)),
            "title" => rec.title = unescape(unquote_double(value)),
            "timestamp" => rec.timestamp = unquote(value).to_string(),
            "source" => rec.source = Some(unquote(value).to_string()),
            "spai_symbol" => rec.symbol = unquote(value).to_string(),
            "lang" => rec.lang = Some(unquote(value).to_string()),
            "title_cs" => rec.title_cs = Some(unescape(unquote_double(value))),
            "pending" => rec.pending = inline_list(value),
            "blocked_by" if value.is_empty() => block = Block::Blocked,
            "blocked_by" => rec.blocked_by = inline_list(value),
            "tags" if value.is_empty() => block = Block::Tags,
            "tags" => rec.tags = inline_list(value),
            "facets" if value.is_empty() => block = Block::Facets,
            _ => {
                rec.extra.push(line.to_string());
                block = Block::Extra;
            }
        }
    }
}

fn facet_line(line: &str, facets: &mut Facets) {
    let Some((key, value)) = line.split_once(':') else {
        facets.extra.push(line.to_string());
        return;
    };
    let value = value.trim().to_string();
    match key.trim() {
        "priority" => facets.priority = Some(value),
        "deadline" => facets.deadline = Some(value),
        "project" => facets.project = Some(value),
        "project_path" => facets.project_path = Some(value),
        _ => facets.extra.push(line.to_string()),
    }
}

/// `[a, b]`, `a, b` or `a` → items without quotes, empty ones dropped.
fn inline_list(value: &str) -> Vec<String> {
    let inner = value
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(value);
    inner
        .split(',')
        .map(|t| unquote(t.trim()).to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Strips one pair of matching single or double quotes.
fn unquote(v: &str) -> &str {
    for q in ['"', '\''] {
        if let Some(inner) = v.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            return inner;
        }
    }
    v
}

/// Strips double quotes only (single quotes may belong to the title).
fn unquote_double(v: &str) -> &str {
    v.strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(v)
}

/// Undoes the YAML escapes the writer makes: `\"` and `\\`.
fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}
