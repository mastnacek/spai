//! Text helpers that reproduce the JavaScript regex semantics pi-spai relies on
//! (`\s`, `trim()`, "token between whitespace") without a regex dependency.

use std::ops::Range;

/// JavaScript `\s`: Unicode white space plus BOM, without U+0085.
pub(super) fn is_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// JavaScript `String.prototype.trim()`.
pub(super) fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// True when `rest[len..]` is empty or starts with white space — the regex
/// `(?:\s|$)` / `(?=\s|$)` after a token.
pub(super) fn boundary_at(rest: &str, len: usize) -> bool {
    rest[len..].chars().next().is_none_or(is_space)
}

/// Leftmost match of `(?:^|\s)TOKEN(?:\s|$)` starting the search at byte `from`.
///
/// `matcher` gets the text after the leading boundary and returns the token
/// length (without trailing white space) and a value; it checks the trailing
/// boundary itself (see [`boundary_at`]). The returned range covers the leading
/// white space, the token and — when `consume_trailing` — one trailing white
/// space character, exactly what the regex match would cover. `^` only counts
/// at byte 0 of the whole text.
pub(super) fn find_token<T>(
    text: &str,
    from: usize,
    consume_trailing: bool,
    mut matcher: impl FnMut(&str) -> Option<(usize, T)>,
) -> Option<(Range<usize>, T)> {
    let mut starts: Vec<(usize, usize)> = Vec::new();
    if from == 0 {
        starts.push((0, 0));
    }
    for (i, c) in text[from..].char_indices() {
        if is_space(c) {
            let start = from + i;
            starts.push((start, start + c.len_utf8()));
        }
    }
    for (start, tok) in starts {
        let Some((len, value)) = matcher(&text[tok..]) else {
            continue;
        };
        let mut end = tok + len;
        if consume_trailing && let Some(c) = text[end..].chars().next() {
            end += c.len_utf8();
        }
        return Some((start..end, value));
    }
    None
}

/// `text.replace(range, " ")`.
pub(super) fn replace_with_space(text: &str, range: Range<usize>) -> String {
    format!("{} {}", &text[..range.start], &text[range.end..])
}

/// `s.replace(/\s{2,}/g, " ")`.
pub(super) fn collapse_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut run = 0usize;
    let mut first = ' ';
    for c in s.chars() {
        if is_space(c) {
            if run == 0 {
                first = c;
            }
            run += 1;
        } else {
            flush_run(&mut out, run, first);
            run = 0;
            out.push(c);
        }
    }
    flush_run(&mut out, run, first);
    out
}

fn flush_run(out: &mut String, run: usize, first: char) {
    match run {
        0 => {}
        1 => out.push(first),
        _ => out.push(' '),
    }
}
