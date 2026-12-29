//! Language guess for short titles: Czech has letters outside ASCII
//! (háčky, čárky), English has none. Czech without diacritics counts as English.

/// True when no letter of `text` is outside ASCII.
pub fn is_english(text: &str) -> bool {
    !text.chars().any(|c| c.is_alphabetic() && !c.is_ascii())
}

#[cfg(test)]
mod tests {
    use super::is_english;

    #[test]
    fn diacritics_mean_not_english() {
        assert!(is_english("Fix the index @api !high :bug:"));
        assert!(!is_english("Čísla 123, ok?"));
        assert!(!is_english("Opravit rejstřík"));
        assert!(is_english(""));
    }
}
