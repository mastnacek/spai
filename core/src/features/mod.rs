//! One folder per CLI command (`add`, `list`, `show`, `set`, `similar`, …).
//! A slice never imports another slice; what two commands share lives in
//! `crate::shared`.

pub mod add;
pub mod calibrate;
pub mod check;
pub mod delete;
pub mod dep;
pub mod list;
pub mod log;
pub mod projects;
pub mod ready;
pub mod reindex;
pub mod renumber;
pub mod search;
pub mod set;
pub mod show;
pub mod similar;
pub mod status;
pub mod where_cmd;
