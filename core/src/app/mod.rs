//! Composition: the command table the CLI and `spai help --json` read, and
//! the glue that gives a slice its projects, settings, client and clock.

mod add;
mod browse;
mod check;
mod clock;
mod known;
mod log;
mod renumber;
mod run;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_add;
#[cfg(test)]
mod tests_browse;
#[cfg(test)]
mod tests_check;
#[cfg(test)]
mod tests_deps;
#[cfg(test)]
mod tests_index_keep;
#[cfg(test)]
mod tests_log;
#[cfg(test)]
mod tests_names;
#[cfg(test)]
mod tests_projects;
#[cfg(test)]
mod tests_renumber;
#[cfg(test)]
mod tests_worktree;

pub use add::{add, add_with, similar, similar_with};
pub use browse::{
    delete, delete_with, dep, dep_with, list, ready, search, search_with, set, set_with, show,
    status, where_,
};
pub use check::{check, check_with};
pub use clock::now_string;
pub use log::{log, log_with};
pub use renumber::{renumber, renumber_with};
pub use run::{Invocation, calibrate, projects, reindex};

/// One CLI command as agents see it in `spai help --json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandSpec {
    pub name: &'static str,
    /// Czech one-line summary for people.
    pub summary: &'static str,
    /// Usage line; empty until the command is implemented.
    pub usage: &'static str,
    /// False for a command whose slice is not implemented; the CLI then exits with code 2.
    pub ready: bool,
}

/// Every command of v1 (`docs/ZADANI.md`) plus `calibrate`, in help order.
pub const COMMANDS: &[CommandSpec] = &[
    cmd(
        "add",
        "zapíše záznam: překlad do EN, vektor, kontrola podobných",
        "spai add \"<text>\" [--project <cesta>] [--force] [--after <id>[,<id>]] [--source <jméno>] [--json]",
    ),
    cmd(
        "similar",
        "najde podobné záznamy, nic nezapíše",
        "spai similar \"<text>\" [--json]",
    ),
    cmd(
        "list",
        "vypíše záznamy, nejnovější první (česky)",
        "spai list [--status <stav>] [--tag <štítek>] [--all] [--project <cesta>] [--json]",
    ),
    cmd(
        "show",
        "ukáže jeden záznam (česky, i tělo; --lang en ukáže původní znění)",
        "spai show <id> [--lang en|cs] [--project <cesta>] [--json]",
    ),
    cmd(
        "set",
        "změní stav záznamu (jméno stavu nebo symbol); --evidence (jen done) zapíše důkaz do logu a do done_evidence",
        "spai set <id> <stav> [--evidence \"<commit nebo brána>\"] [--project <cesta>] [--json]",
    ),
    cmd(
        "log",
        "připíše záznam do sekce `## Log` v těle záznamu (průběh, předání); text se neukládá přeložený",
        "spai log <id> \"<text>\" [--source <jméno>] [--project <cesta>] [--json]",
    ),
    cmd(
        "delete",
        "smaže záznam (soubor, index, databázi); jeho ID se znovu nepoužije",
        "spai delete <id> [--project <cesta>] [--dry-run] [--json]",
    ),
    cmd(
        "renumber",
        "dá záznamu s duplicitním ID další volné ID; --duplicates to udělá pro všechny duplicity (nejstarší soubor ID ponechá)",
        "spai renumber <soubor> [--force] [--project <cesta>] [--dry-run] [--json] | spai renumber --duplicates [--project <cesta> | --all] [--dry-run] [--json]",
    ),
    cmd(
        "dep",
        "přidá nebo odebere blokující záznam (blocked_by); cyklus odmítne",
        "spai dep <id> <blokující-id> [--remove] [--project <cesta>] [--json]",
    ),
    cmd(
        "ready",
        "todo a čekající záznamy, které nic otevřeného neblokuje",
        "spai ready [--all] [--project <cesta>] [--json]",
    ),
    cmd(
        "check",
        "zkontroluje backlogy (ID, frontmatter, řádek SPAI, závislosti, index, DB); --fix opraví jen bezpečné; kód 4 = zůstaly chyby",
        "spai check [--project <cesta> | --all] [--fix] [--json]",
    ),
    cmd(
        "search",
        "sémantické a textové hledání ve všech projektech",
        "spai search \"<dotaz>\" [--project <cesta>] [--limit <n>] [--json]",
    ),
    cmd(
        "status",
        "počty záznamů podle stavu",
        "spai status [--all] [--project <cesta>] [--json]",
    ),
    cmd(
        "where",
        "ukáže, do kterého projektu patří pracovní složka a proč (nejbližší backlog, worktree)",
        "spai where [--project <cesta>] [--json]",
    ),
    cmd(
        "projects",
        "projekty s backlogem (sám je vyhledá): záznamy a vektory; --rescan prohledá kořeny hned",
        "spai projects [--rescan] [--json]",
    ),
    cmd(
        "reindex",
        "přestaví index, doplní vektory a překlady (názvy i česká těla); --retranslate je přeloží znovu novým promptem",
        "spai reindex [--project <cesta> | --all] [--dry-run] [--retranslate] [--json]",
    ),
    cmd(
        "calibrate",
        "rozložení podobností a příklady dvojic pro výběr prahu",
        "spai calibrate [--json]",
    ),
    cmd(
        "help",
        "nápověda; --json popíše všechny příkazy",
        "spai help [--json]",
    ),
];

const fn cmd(name: &'static str, summary: &'static str, usage: &'static str) -> CommandSpec {
    CommandSpec {
        name,
        summary,
        usage,
        ready: true,
    }
}

/// The command named `name`, if it exists.
pub fn command(name: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.name == name)
}
