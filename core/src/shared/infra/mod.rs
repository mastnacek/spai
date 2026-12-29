//! Deep modules at the system edge: `store` (backlog on disk), `settings`
//! (`spai-settings.json`, API key), `openrouter` (embeddings, translation),
//! `db` (central SQLite: records, English texts, vectors, full text),
//! `vectors` (cosine, vector text) and `projects` (which backlogs exist).

pub mod czech_body;
pub mod db;
pub mod openrouter;
pub mod projects;
pub mod settings;
pub mod store;
pub mod vectors;
