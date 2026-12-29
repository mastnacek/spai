//! `spai-settings.json` (shared with the herdr sidebar) and the OpenRouter key.
//!
//! The key is read by code at run time and wrapped in [`ApiKey`], which never
//! prints its value. Everything that touches the environment goes through
//! [`Env`], so tests need no process-wide variables.

#[cfg(test)]
mod tests;

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub const DEFAULT_CHAT_MODEL: &str = "google/gemini-2.5-flash-lite";
pub const DEFAULT_EMBEDDING_MODEL: &str = "qwen/qwen3-embedding-8b";
/// Duplicate threshold in percent (`add` refuses at this score or more).
pub const DEFAULT_THRESHOLD: u8 = 85;
/// Related threshold in percent: from here to the duplicate threshold is only information.
/// The sidebar drops this key when it saves the settings, hence a default.
pub const DEFAULT_RELATED_THRESHOLD: u8 = 80;
const SETTINGS_FILE: &str = "spai-settings.json";

/// The places settings and key come from.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// `HERDR_PLUGIN_CONFIG_DIR`.
    pub config_dir: Option<PathBuf>,
    /// `%APPDATA%`.
    pub appdata: Option<PathBuf>,
    /// `USERPROFILE` or `HOME`.
    pub home: Option<PathBuf>,
    /// `OPENROUTER_API_KEY`.
    pub api_key: Option<String>,
    /// `SPAI_DB`: path of the database file.
    pub db: Option<PathBuf>,
    /// `LOCALAPPDATA`.
    pub local_appdata: Option<PathBuf>,
}

impl Env {
    pub fn from_process() -> Env {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        Env {
            config_dir: var("HERDR_PLUGIN_CONFIG_DIR").map(PathBuf::from),
            appdata: var("APPDATA").map(PathBuf::from),
            home: var("USERPROFILE")
                .or_else(|| var("HOME"))
                .map(PathBuf::from),
            api_key: std::env::var("OPENROUTER_API_KEY")
                .ok()
                .filter(|k| !k.trim().is_empty()),
            db: var("SPAI_DB").map(PathBuf::from),
            local_appdata: var("LOCALAPPDATA").map(PathBuf::from),
        }
    }
}

/// OpenRouter API key. `Debug` shows no value; only [`ApiKey::expose`] does.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(value: &str) -> Option<ApiKey> {
        let value = value.trim();
        (!value.is_empty()).then(|| ApiKey(value.to_string()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(***)")
    }
}

/// Models and similarity thresholds (percent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub chat_model: String,
    pub embedding_model: String,
    pub similarity_threshold: u8,
    pub related_threshold: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            chat_model: DEFAULT_CHAT_MODEL.to_string(),
            embedding_model: DEFAULT_EMBEDDING_MODEL.to_string(),
            similarity_threshold: DEFAULT_THRESHOLD,
            related_threshold: DEFAULT_RELATED_THRESHOLD,
        }
    }
}

/// Candidate settings files, best first.
fn settings_candidates(env: &Env) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(dir) = &env.config_dir {
        paths.push(dir.join(SETTINGS_FILE));
    }
    if let Some(appdata) = &env.appdata {
        let dir = appdata.join("herdr/plugins/config/pi.herdr-sidebar");
        paths.push(dir.join(SETTINGS_FILE));
    }
    if let Some(home) = &env.home {
        paths.push(home.join(".pi/agent").join(SETTINGS_FILE));
    }
    paths
}

/// The settings file as JSON: the first candidate that exists and parses.
fn settings_json(env: &Env) -> Option<Value> {
    settings_candidates(env).iter().find_map(|p| read_json(p))
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn text_field(json: &Value, key: &str) -> Option<String> {
    json.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Settings from the file; a missing file or key gives the default.
pub fn load_settings(env: &Env) -> Settings {
    let mut settings = Settings::default();
    let Some(json) = settings_json(env) else {
        return settings;
    };
    if let Some(m) = text_field(&json, "chat_model") {
        settings.chat_model = m;
    }
    if let Some(m) = text_field(&json, "embedding_model") {
        settings.embedding_model = m;
    }
    if let Some(t) = json.get("similarity_threshold").and_then(Value::as_u64) {
        settings.similarity_threshold = u8::try_from(t.min(100)).unwrap_or(DEFAULT_THRESHOLD);
    }
    if let Some(t) = json.get("related_threshold").and_then(Value::as_u64) {
        settings.related_threshold = u8::try_from(t.min(100)).unwrap_or(DEFAULT_RELATED_THRESHOLD);
    }
    settings
}

/// Key from `OPENROUTER_API_KEY`, then `api_key` in the settings file, then
/// the `openrouter` entry of `~/.pi/agent/auth.json` (`access`, `key` or `apiKey`).
pub fn load_api_key(env: &Env) -> Option<ApiKey> {
    if let Some(key) = env.api_key.as_deref().and_then(ApiKey::new) {
        return Some(key);
    }
    if let Some(key) = settings_json(env)
        .and_then(|j| text_field(&j, "api_key"))
        .as_deref()
        .and_then(ApiKey::new)
    {
        return Some(key);
    }
    let auth = read_json(&env.home.as_ref()?.join(".pi/agent/auth.json"))?;
    let entry = auth.get("openrouter")?;
    ["access", "key", "apiKey"]
        .iter()
        .find_map(|k| text_field(entry, k))
        .as_deref()
        .and_then(ApiKey::new)
}
