//! `spai-core` — SPAI tasks, ideas and notes for every agent.
//!
//! Layout (see `ARCHITECTURE.md`): `features/<command>` is one CLI command,
//! `shared/kernel` the pure SPAI syntax and record model, `shared/infra` the
//! deep modules at the system edge (files, OpenRouter, vectors), `app` the
//! composition (context, command table). The binary in `cli` only parses
//! arguments, prints and sets the exit code.

pub mod app;
pub mod features;
pub mod shared;
