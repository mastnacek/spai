//! Shared core: `kernel` (pure SPAI syntax and record model, no I/O) and
//! `infra` (store, OpenRouter, vectors). Added phase by phase, see
//! `docs/ZADANI.md`.

pub mod capture;
pub mod cmd_error;
pub mod entries;
pub mod infra;
pub mod kernel;
