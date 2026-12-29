//! `spai` — SPAI tasks, ideas and notes from the command line, for people and
//! for AI agents. Every command takes `--json` (exactly one JSON object on
//! stdout, messages on stderr) and `--help`; exit codes: 0 done, 1 error,
//! 2 wrong use, 3 a similar record already exists (`add`), 4 errors left after
//! `check`. The work lives in
//! `spai-core`; this is only arguments, printing and the exit code.

mod args;
mod output;
mod render;

use std::process::ExitCode;

use args::{take_flag, take_value};
use output::{done, fail, finish, print_help, warn};
use spai_core::app::{Invocation, command};
use spai_core::shared::infra::settings::Env;

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let json = take_flag(&mut args, "--json");
    let help = take_flag(&mut args, "--help") | take_flag(&mut args, "-h");
    let all = take_flag(&mut args, "--all");
    let dry_run = take_flag(&mut args, "--dry-run");
    let rescan = take_flag(&mut args, "--rescan");
    let fix = take_flag(&mut args, "--fix");
    let force = take_flag(&mut args, "--force");
    let duplicates = take_flag(&mut args, "--duplicates");
    let retranslate = take_flag(&mut args, "--retranslate");
    let lang = match take_value(&mut args, "--lang") {
        Ok(l) if l.as_deref().is_none_or(|l| matches!(l, "en" | "cs")) => l,
        Ok(_) => return fail(json, "spai", "--lang bere en nebo cs", 2),
        Err(m) => return fail(json, "spai", &m, 2),
    };
    let source = match take_value(&mut args, "--source") {
        Ok(s) => s,
        Err(m) => return fail(json, "spai", &m, 2),
    };
    let project = match take_value(&mut args, "--project") {
        Ok(p) => p,
        Err(m) => return fail(json, "spai", &m, 2),
    };
    let remove = take_flag(&mut args, "--remove");
    let evidence = match take_value(&mut args, "--evidence") {
        Ok(e) => e,
        Err(m) => return fail(json, "spai", &m, 2),
    };
    let (mut status, tag, limit, after) = match (
        take_value(&mut args, "--status"),
        take_value(&mut args, "--tag"),
        take_value(&mut args, "--limit"),
        take_value(&mut args, "--after"),
    ) {
        (Ok(s), Ok(t), Ok(l), Ok(a)) => (s, t, l, a),
        (Err(m), _, _, _) | (_, Err(m), _, _) | (_, _, Err(m), _) | (_, _, _, Err(m)) => {
            return fail(json, "spai", &m, 2);
        }
    };
    let Ok(limit) = limit.map(|l| l.parse::<usize>()).transpose() else {
        return fail(json, "spai", "--limit potřebuje celé číslo", 2);
    };
    let name = if args.is_empty() {
        "help".to_string()
    } else {
        args.remove(0)
    };

    let Some(spec) = command(&name) else {
        if help || name == "help" {
            print_help(json);
            return ExitCode::SUCCESS;
        }
        return fail(
            json,
            &name,
            &format!("neznámý příkaz „{name}“ — viz `spai help`"),
            2,
        );
    };
    if name == "help" {
        print_help(json);
        return ExitCode::SUCCESS;
    }
    if !spec.ready {
        return fail(
            json,
            &name,
            &format!("příkaz `{name}` zatím není hotový"),
            2,
        );
    }
    if help {
        println!("{}\n  {}", spec.usage, spec.summary);
        return ExitCode::SUCCESS;
    }
    let mut text = String::new();
    let wanted = match name.as_str() {
        "renumber" if duplicates => 0,
        "add" | "similar" | "show" | "search" | "delete" | "renumber" => 1,
        "set" | "dep" | "log" => 2,
        _ => 0,
    };
    if args.len() < wanted {
        return fail(
            json,
            &name,
            &format!("chybí argument — viz `spai {name} --help`"),
            2,
        );
    }
    if wanted > 0 {
        text = args.remove(0);
    }
    let mut blocker = None;
    let mut note = None;
    if wanted == 2 && name == "dep" {
        blocker = Some(args.remove(0));
    } else if wanted == 2 && name == "log" {
        note = Some(args.remove(0));
    } else if wanted == 2 {
        status = Some(args.remove(0));
    }
    if let Some(extra) = args.first() {
        return fail(
            json,
            &name,
            &format!("nečekaný argument „{extra}“ — viz `spai {name} --help`"),
            2,
        );
    }
    let Ok(cwd) = std::env::current_dir() else {
        return fail(json, &name, "nelze zjistit pracovní složku", 1);
    };
    let inv = Invocation {
        cwd,
        project: project.map(Into::into),
        all,
        dry_run,
        text,
        force,
        source,
        status,
        tag,
        limit,
        blocker,
        remove,
        after,
        rescan,
        fix,
        evidence,
        note,
        duplicates,
        lang,
        retranslate,
    };
    let env = Env::from_process();
    match name.as_str() {
        "add" => match spai_core::app::add(&inv, &env) {
            Ok(report) => {
                warn(&report.warnings);
                done(json, &name, &report, render::add, report.exit_code())
            }
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        "similar" => match spai_core::app::similar(&inv, &env) {
            Ok(report) => {
                warn(&report.warnings);
                done(json, &name, &report, render::similar, 0)
            }
            Err(message) => fail(json, &name, &message, 1),
        },
        "projects" => match spai_core::app::projects(&inv, &env) {
            Ok(report) => done(json, &name, &report, render::projects, 0),
            Err(message) => fail(json, &name, &message, 1),
        },
        "calibrate" => match spai_core::app::calibrate(&inv, &env) {
            Ok(report) => done(json, &name, &report, render::calibrate, 0),
            Err(message) => fail(json, &name, &message, 1),
        },
        "reindex" => match spai_core::app::reindex(&inv, &env) {
            Ok(report) => {
                let code = u8::from(report.has_errors());
                done(json, &name, &report, render::reindex, code)
            }
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        "list" => finish(json, &name, spai_core::app::list(&inv, &env), render::list),
        "show" => finish(json, &name, spai_core::app::show(&inv, &env), render::show),
        "set" => match spai_core::app::set(&inv, &env) {
            Ok(report) => {
                warn(&report.warnings);
                done(json, &name, &report, render::set, 0)
            }
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        "log" => match spai_core::app::log(&inv, &env) {
            Ok(report) => {
                warn(&report.warnings);
                done(json, &name, &report, render::log, 0)
            }
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        "delete" => match spai_core::app::delete(&inv, &env) {
            Ok(report) => {
                warn(&report.warnings);
                done(json, &name, &report, render::delete, 0)
            }
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        "renumber" => match spai_core::app::renumber(&inv, &env) {
            Ok(report) => {
                warn(&report.warnings);
                done(json, &name, &report, render::renumber, 0)
            }
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        "check" => match spai_core::app::check(&inv, &env) {
            Ok(report) => done(json, &name, &report, render::check, report.exit_code()),
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        "where" => done(
            json,
            &name,
            &spai_core::app::where_(&inv),
            render::where_cmd,
            0,
        ),
        "dep" => finish(json, &name, spai_core::app::dep(&inv, &env), render::dep),
        "ready" => match spai_core::app::ready(&inv, &env) {
            Ok(report) => {
                warn(&report.warnings);
                done(json, &name, &report, render::ready, 0)
            }
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        "status" => finish(
            json,
            &name,
            spai_core::app::status(&inv, &env),
            render::status,
        ),
        "search" => match spai_core::app::search(&inv, &env) {
            Ok(report) => {
                warn(&report.warnings);
                done(json, &name, &report, render::search, 0)
            }
            Err(e) => fail(json, &name, &e.to_string(), e.code()),
        },
        _ => fail(json, &name, &format!("příkaz `{name}` nemá obsluhu"), 1),
    }
}
