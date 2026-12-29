//! What is left of vectors once they live in the database (`infra/db`):
//! cosine similarity, the text that is embedded and its hash.

#[cfg(test)]
mod tests;

/// Cosine similarity; 0 for vectors of different length or without length.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (f64::from(*x), f64::from(*y));
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        return 0.0;
    }
    (dot / (na.sqrt() * nb.sqrt())) as f32
}

/// The text that is embedded: `<Type>: <title> [<tags joined by space>]`,
/// exactly as the sidebar builds it.
pub fn vector_text(kind: &str, title: &str, tags: &[String]) -> String {
    format!("{kind}: {title} [{}]", tags.join(" "))
}

/// FNV-1a 64 as 16 hex digits: stable across versions and platforms.
pub fn text_hash(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}
