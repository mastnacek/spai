//! OpenRouter at the system edge: embeddings and translation behind the
//! [`Llm` trait](Llm), so tests use a fake and never touch the network.
//!
//! The real client ([`OpenRouter`]) is the only code that talks HTTP. Errors
//! are short sentences and never contain the API key.

#[cfg(test)]
pub(crate) mod fake;
mod http;
mod keep;
mod prompt;
mod protect;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_keep;

use std::fmt;

pub use http::OpenRouter;
pub use keep::COMMAND_NAMES;

/// Texts per embeddings request.
pub const EMBED_BATCH: usize = 16;

/// Language of a translation target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Cs,
}

impl Lang {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Cs => "Czech",
        }
    }
}

/// Why a call failed; the text never holds the API key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmError(pub String);

impl fmt::Display for LlmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LlmError {}

/// Ends the message of a reply that was rejected (a token or kept term lost).
pub(crate) const REJECTED: &str = "record left as it was";

impl LlmError {
    /// The model answered, but the answer changed what must stay as written.
    pub fn is_rejection(&self) -> bool {
        self.0.ends_with(REJECTED)
    }
}

/// What the commands need from OpenRouter.
pub trait Llm {
    /// Embedding model; it goes into `.vectors.json`.
    fn embedding_model(&self) -> &str;

    /// One vector per text, in the order of `texts`.
    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, LlmError>;

    /// `text` in language `to`. SPAI tokens (prefix, `@x`, `!x`, `:tag:`)
    /// come back exactly as they went in.
    fn translate(&self, text: &str, to: Lang) -> Result<String, LlmError>;
}
