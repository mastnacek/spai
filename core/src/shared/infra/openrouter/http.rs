//! The real client: `ureq` against `https://openrouter.ai/api/v1`.

use std::time::Duration;

use serde_json::{Value, json};

use super::prompt::system_prompt;
use super::protect::protect;
use super::{EMBED_BATCH, Lang, Llm, LlmError};
use crate::shared::infra::settings::{ApiKey, Settings};

const BASE_URL: &str = "https://openrouter.ai/api/v1";
const REFERER: &str = "https://github.com/mastnacek/spai";
const TITLE: &str = "spai";
const TIMEOUT: Duration = Duration::from_secs(60);

pub struct OpenRouter {
    key: ApiKey,
    chat_model: String,
    embedding_model: String,
    agent: ureq::Agent,
}

impl OpenRouter {
    pub fn new(key: ApiKey, settings: &Settings) -> OpenRouter {
        OpenRouter {
            key,
            chat_model: settings.chat_model.clone(),
            embedding_model: settings.embedding_model.clone(),
            agent: ureq::AgentBuilder::new().timeout(TIMEOUT).build(),
        }
    }

    /// Text without the key, whatever the server or the transport echoed.
    fn clean(&self, text: &str) -> String {
        text.replace(self.key.expose(), "***")
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, LlmError> {
        let url = format!("{BASE_URL}/{path}");
        let response = self
            .agent
            .post(&url)
            .set("Authorization", &format!("Bearer {}", self.key.expose()))
            .set("Content-Type", "application/json")
            .set("HTTP-Referer", REFERER)
            .set("X-Title", TITLE)
            .send_string(&body.to_string());
        let text = match response {
            Ok(r) => r
                .into_string()
                .map_err(|e| self.error(&format!("cannot read the OpenRouter response: {e}")))?,
            Err(ureq::Error::Status(code, r)) => {
                let body = r.into_string().unwrap_or_default();
                return Err(
                    self.error(&format!("OpenRouter answered {code}{}", api_message(&body)))
                );
            }
            Err(e) => return Err(self.error(&format!("cannot reach OpenRouter: {e}"))),
        };
        let value: Value = serde_json::from_str(&text)
            .map_err(|_| self.error("OpenRouter sent an unreadable response"))?;
        if let Some(message) = value.pointer("/error/message").and_then(Value::as_str) {
            return Err(self.error(&format!("OpenRouter: {message}")));
        }
        Ok(value)
    }

    pub(super) fn error(&self, message: &str) -> LlmError {
        LlmError(self.clean(message))
    }

    fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, LlmError> {
        let body = json!({ "model": self.embedding_model, "input": texts });
        let response = self.post("embeddings", &body)?;
        let data = response
            .get("data")
            .and_then(Value::as_array)
            .ok_or_else(|| self.error("OpenRouter sent no embeddings"))?;
        let mut slots: Vec<Option<Vec<f32>>> = vec![None; texts.len()];
        for (position, item) in data.iter().enumerate() {
            let index = item
                .get("index")
                .and_then(Value::as_u64)
                .map_or(position, |i| i as usize);
            let vector = item.get("embedding").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(Value::as_f64)
                    .map(|f| f as f32)
                    .collect()
            });
            if let (Some(slot), Some(vector)) = (slots.get_mut(index), vector) {
                *slot = Some(vector);
            }
        }
        slots
            .into_iter()
            .enumerate()
            .map(|(i, v)| v.ok_or_else(|| self.error(&format!("no embedding for text {i}"))))
            .collect()
    }
}

/// `: <message>` from an error body, or nothing.
fn api_message(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .map(|m| format!(": {m}"))
        .unwrap_or_default()
}

impl Llm for OpenRouter {
    fn embedding_model(&self) -> &str {
        &self.embedding_model
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, LlmError> {
        let mut all = Vec::with_capacity(texts.len());
        for batch in texts.chunks(EMBED_BATCH) {
            all.extend(self.embed_batch(batch)?);
        }
        Ok(all)
    }

    fn translate(&self, text: &str, to: Lang) -> Result<String, LlmError> {
        let protected = protect(text);
        let body = json!({
            "model": self.chat_model,
            "temperature": 0,
            "messages": [
                { "role": "system", "content": system_prompt(to) },
                { "role": "user", "content": format!("<source_text>{}</source_text>", protected.text) },
            ],
        });
        let response = self.post("chat/completions", &body)?;
        let content = response
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| self.error("OpenRouter sent no translation"))?;
        let content = content
            .trim()
            .trim_start_matches("<source_text>")
            .trim_end_matches("</source_text>");
        protected.restore(content).map_err(|m| self.error(&m))
    }
}
