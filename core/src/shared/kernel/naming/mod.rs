//! Slugs, file names and ids (`storage-format.ts` of pi-spai).

#[cfg(test)]
mod tests;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// File-name fallback when the title leaves no slug.
pub const EMPTY_SLUG: &str = "polozka";

/// JavaScript `\s`, as in pi-spai's regexes.
fn is_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// URL/file slug: NFD without diacritics, lower case, only `[a-z0-9_ -]`,
/// runs of space/`_`/`-` become one `-`, no edge dashes, **at most 50
/// characters** (cut after the dash trimming, as pi-spai does, so a cut may
/// leave a trailing `-`).
pub fn slugify(text: &str) -> String {
    slug_full(text).chars().take(50).collect()
}

/// Like [`slugify`] but a cut never lands inside a word: a slug over 50
/// characters ends at the last whole word that fits (no trailing dash). One
/// word longer than 50 characters is still cut hard.
pub fn word_slug(text: &str) -> String {
    let full = slug_full(text);
    if full.chars().count() <= 50 {
        return full;
    }
    let cut: String = full.chars().take(50).collect();
    let at_boundary = full[cut.len()..].starts_with('-');
    let slug = if at_boundary {
        cut.as_str()
    } else {
        cut.rfind('-').map_or(cut.as_str(), |i| &cut[..i])
    };
    slug.trim_end_matches('-').to_string()
}

/// The slug before the length cut.
fn slug_full(text: &str) -> String {
    let lowered: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase();
    let mut slug = String::new();
    let mut pending_dash = false;
    for c in lowered.trim_matches(is_space).chars() {
        if c.is_ascii_alphanumeric() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            slug.push(c);
        } else if is_space(c) || c == '_' || c == '-' {
            pending_dash = true;
        }
    }
    slug
}

/// `<YYYY-MM-DD>-<SPAI-NNN>-<slug>.md` with pi-spai's slug (cut at 50
/// characters, maybe mid-word); an empty slug becomes [`EMPTY_SLUG`].
pub fn file_name(date: &str, id: &str, title: &str) -> String {
    named(date, id, slugify(title))
}

/// File name of a record `spai` writes: the slug ends at a whole word.
pub fn record_file_name(date: &str, id: &str, title: &str) -> String {
    named(date, id, word_slug(title))
}

fn named(date: &str, id: &str, slug: String) -> String {
    let slug = if slug.is_empty() { EMPTY_SLUG } else { &slug };
    format!("{date}-{id}-{slug}.md")
}

/// Number of an id of the form `SPAI-<digits>` (case-insensitive, whole string).
fn id_number(id: &str) -> Option<u64> {
    let (head, n) = id.split_at_checked(5)?;
    if !head.eq_ignore_ascii_case("SPAI-") || n.is_empty() || !n.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    n.parse().ok()
}

/// The first `SPAI-<digits>` in a file name, normalized to `SPAI-<digits>`.
pub fn id_from_file_name(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("spai-") {
        let start = from + i + 5;
        let n = lower[start..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        if n > 0 {
            return Some(format!("SPAI-{}", &name[start..start + n]));
        }
        from = start;
    }
    None
}

/// The file name with its first `SPAI-<digits>` replaced by `id`; `None` when it has none.
pub fn rename_id(name: &str, id: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("spai-") {
        let start = from + i + 5;
        let n = lower[start..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        if n > 0 {
            return Some(format!("{}{id}{}", &name[..start - 5], &name[start + n..]));
        }
        from = start;
    }
    None
}

/// Words of the slug in a record file name (`2026-10-05-SPAI-020-hello-world.md`
/// → `hello world`); `None` when the name has none.
pub fn title_from_file_name(name: &str) -> Option<String> {
    let stem = name.strip_suffix(".md").unwrap_or(name);
    let lower = stem.to_ascii_lowercase();
    let at = lower.find("spai-")?;
    let digits = lower[at + 5..]
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    let slug = stem[at + 5 + digits..].trim_matches(['-', '_', ' ']);
    let title = slug.replace(['-', '_'], " ");
    let title = title.trim();
    (!title.is_empty() && title != EMPTY_SLUG).then(|| title.to_string())
}

/// Ids visible in a directory listing, without duplicates, in order. Needed
/// because the index only knows files it has seen (SPAI-009).
pub fn ids_from_file_names<S: AsRef<str>>(names: &[S]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for name in names {
        if let Some(id) = id_from_file_name(name.as_ref())
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids
}

/// Highest number among the index ids and the ids in the file names; 0 when none.
fn highest<A: AsRef<str>, B: AsRef<str>>(index_ids: &[A], file_names: &[B]) -> u64 {
    let from_index = index_ids.iter().filter_map(|id| id_number(id.as_ref()));
    let from_files = ids_from_file_names(file_names)
        .into_iter()
        .filter_map(|id| id_number(&id));
    from_index.chain(from_files).max().unwrap_or(0)
}

/// Highest id ever seen (`SPAI-012`, at least three digits); `None` when there is none.
/// It is kept in `.index.json` as `lastId` so a deleted id is never handed out again.
pub fn last_id<A: AsRef<str>, B: AsRef<str>>(index_ids: &[A], file_names: &[B]) -> Option<String> {
    match highest(index_ids, file_names) {
        0 => None,
        n => Some(format!("SPAI-{n:03}")),
    }
}

/// Next free id: highest number among the index ids (its `lastId` too) and the
/// ids in the file names, plus one, at least three digits (`SPAI-001`).
pub fn next_id<A: AsRef<str>, B: AsRef<str>>(index_ids: &[A], file_names: &[B]) -> String {
    format!("SPAI-{:03}", highest(index_ids, file_names) + 1)
}
