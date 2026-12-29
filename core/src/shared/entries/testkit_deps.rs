//! Todo files with blockers, for the tests of `dep` and `ready`.

/// `(file name, text)` of todo `SPAI-00<n>` with the given status and blockers.
/// It carries a key spai does not know (`area`) and a body after the SPAI line.
pub(crate) fn todo(n: u32, status: &str, blocked_by: &[&str]) -> (String, String) {
    let blocked = if blocked_by.is_empty() {
        String::new()
    } else {
        format!("blocked_by: [{}]\n", blocked_by.join(", "))
    };
    let text = format!(
        "---\ntype: Todo\ntitle: \"T{n}\"\ntimestamp: 2026-11-1{n} 10:00:00\nstatus: {status}\n\
         spai_symbol: '.'\n{blocked}area: Notes\n---\n\n# SPAI-00{n}: T{n}\n\n. T{n}\n\nbody {n}\n"
    );
    (format!("2026-11-1{n}-SPAI-00{n}-t{n}.md"), text)
}
