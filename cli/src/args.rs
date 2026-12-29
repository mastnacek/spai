//! Flags and values taken out of the argument list.

/// Removes every `flag` from `args`; true when there was one.
pub fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|a| a != flag);
    args.len() != before
}

/// Removes `flag <value>`; an error when the value is missing.
pub fn take_value(args: &mut Vec<String>, flag: &str) -> Result<Option<String>, String> {
    let Some(at) = args.iter().position(|a| a == flag) else {
        return Ok(None);
    };
    if at + 1 >= args.len() {
        return Err(format!("{flag} potřebuje hodnotu"));
    }
    let value = args.remove(at + 1);
    args.remove(at);
    Ok(Some(value))
}
