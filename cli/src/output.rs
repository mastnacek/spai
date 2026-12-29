//! Printing: a report as one JSON object or as text, messages on stderr, `spai help`.

use std::process::ExitCode;

use serde::Serialize;
use serde_json::json;
use spai_core::app::COMMANDS;
use spai_core::shared::cmd_error::CmdError;

/// Prints a report as one JSON object or as text; the exit code is `code` (0 is "ok").
pub fn done<T: Serialize>(
    json: bool,
    command: &str,
    report: &T,
    text: fn(&T) -> String,
    code: u8,
) -> ExitCode {
    if json {
        match serde_json::to_value(report) {
            Ok(data) => println!(
                "{}",
                json!({ "ok": code == 0, "command": command, "data": data })
            ),
            Err(e) => return fail(true, command, &e.to_string(), 1),
        }
    } else {
        print!("{}", text(report));
    }
    ExitCode::from(code)
}

/// A report that has no messages of its own, or a failure.
pub fn finish<T: Serialize>(
    json: bool,
    command: &str,
    result: Result<T, CmdError>,
    text: fn(&T) -> String,
) -> ExitCode {
    match result {
        Ok(report) => done(json, command, &report, text, 0),
        Err(e) => fail(json, command, &e.to_string(), e.code()),
    }
}

/// Messages of a finished command go to stderr.
pub fn warn(messages: &[String]) {
    for m in messages {
        eprintln!("pozor: {m}");
    }
}

pub fn print_help(json: bool) {
    if json {
        let commands: Vec<_> = COMMANDS
            .iter()
            .map(|c| json!({ "name": c.name, "summary": c.summary, "usage": c.usage, "ready": c.ready }))
            .collect();
        println!(
            "{}",
            json!({ "ok": true, "command": "help", "data": { "commands": commands } })
        );
        return;
    }
    println!(
        "spai {} — úkoly, nápady a poznámky ve SPAI syntaxi\n",
        env!("CARGO_PKG_VERSION")
    );
    for c in COMMANDS {
        let mark = if c.ready { "" } else { "  (zatím ne)" };
        println!("  {:<10} {}{mark}", c.name, c.summary);
    }
    println!(
        "\nVolby: --json (pro agenty), --help, --project <cesta>, --all, --dry-run, --rescan, --force, --source <jméno>,\n       --status <stav>, --tag <štítek>, --limit <n>, --after <id>[,<id>], --remove, --fix, --duplicates"
    );
}

pub fn fail(json: bool, command: &str, message: &str, code: u8) -> ExitCode {
    eprintln!("chyba: {message}");
    if json {
        println!(
            "{}",
            json!({ "ok": false, "command": command, "error": message, "code": code })
        );
    }
    ExitCode::from(code)
}
