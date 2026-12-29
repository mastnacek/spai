# spai

Univerzální příkazová řádka pro úkoly, nápady a poznámky ve SPAI syntaxi — pro lidi i pro AI
agenty (Claude Code, pi, agy …). Záznamy v `<projekt>/docs/spai/` ve formátu pi-spai a sidebaru
v herdr; ukládá anglicky, ukazuje česky; před zápisem hledá podobné záznamy (vektory přes
OpenRouter).

```sh
spai add ". Opravit timeout IPC @2026-12-01 !high :ipc:bug:"
spai similar "timeout v IPC mostu"
spai list --status todo
spai help --json        # popis všech příkazů pro agenty
```

Návrh: `docs/ZADANI.md`. Architektura a pravidla kódu: `ARCHITECTURE.md`.

Instalace: `cargo install --git https://github.com/mastnacek/spai spai-cli`.
