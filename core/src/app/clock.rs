//! The one place that reads the clock: local time as pi-spai writes it
//! (`YYYY-MM-DD HH:MM:SS`, not UTC).

use chrono::Local;

/// Now in local time, as the store, `.index.json` and the database write it.
pub fn now_string() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}
