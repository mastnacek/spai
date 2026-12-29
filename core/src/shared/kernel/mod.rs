//! Pure SPAI kernel — syntax, record model, naming and `.index.json`, no I/O.
//!
//! Format source of truth is pi-spai (`src/spai.ts`, `src/storage-format.ts`);
//! the kernel reads and writes the same files byte for byte. Nothing here reads
//! the clock or the disk: the current year and the file contents come in as
//! parameters.

pub mod chunks;
pub mod deps;
pub mod index;
pub mod lang;
pub mod log;
pub mod model;
pub mod naming;
pub mod record;
pub mod syntax;
