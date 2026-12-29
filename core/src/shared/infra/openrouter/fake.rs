//! Fake client for tests: deterministic vectors from the text, marked
//! translations, and a log of what was asked.

use std::cell::RefCell;

use super::protect::protect;
use super::{Lang, Llm, LlmError};

pub(crate) const DIMENSIONS: usize = 16;

#[derive(Default)]
pub(crate) struct FakeLlm {
    pub(crate) embedded: RefCell<Vec<String>>,
    pub(crate) translated: RefCell<Vec<String>>,
    /// Texts that make `embed` / `translate` fail.
    pub(crate) fail_on: Option<String>,
    /// Texts whose translation comes back rejected (a kept term changed).
    pub(crate) reject_on: Option<String>,
}

/// Bag-of-words vector: texts that share words are close in cosine.
pub(crate) fn vector_of(text: &str) -> Vec<f32> {
    let mut v = vec![0.0_f32; DIMENSIONS];
    for word in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
        let h = word.bytes().fold(7_usize, |h, b| {
            h.wrapping_mul(31).wrapping_add(usize::from(b))
        });
        v[h % DIMENSIONS] += 1.0;
    }
    v
}

impl Llm for FakeLlm {
    fn embedding_model(&self) -> &str {
        "fake/embed"
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, LlmError> {
        for t in texts {
            if self.fail_on.as_deref().is_some_and(|f| t.contains(f)) {
                return Err(LlmError("fake embed failure".to_string()));
            }
            self.embedded.borrow_mut().push((*t).to_string());
        }
        Ok(texts.iter().map(|t| vector_of(t)).collect())
    }

    /// Czech to English: `en(<text>)`, tokens kept exactly like the real client.
    fn translate(&self, text: &str, to: Lang) -> Result<String, LlmError> {
        if self.fail_on.as_deref().is_some_and(|f| text.contains(f)) {
            return Err(LlmError("fake translate failure".to_string()));
        }
        if self.reject_on.as_deref().is_some_and(|f| text.contains(f)) {
            return Err(LlmError(format!(
                "translation changed a kept term; {}",
                super::REJECTED
            )));
        }
        self.translated.borrow_mut().push(text.to_string());
        let protected = protect(text);
        let tag = if to == Lang::En { "en" } else { "cs" };
        protected
            .restore(&format!("{tag}({})", protected.text))
            .map_err(LlmError)
    }
}
