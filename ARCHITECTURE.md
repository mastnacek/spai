# Architektura

Modulární monolit: vertical slices + tenké sdílené jádro, deep modules jen na hranicích
(soubory, OpenRouter). Návrh je v
`docs/ZADANI.md`.

## Struktura

```
core/src/
  features/<příkaz>/     # jeden příkaz CLI = jeden slice (add, list, show, set, similar, …)
    mod.rs               # vstup: fn run(args, ctx) -> Result<Report>
    tests.rs
  shared/
    kernel/              # čisté typy a syntaxe SPAI: prefixy, metadata, záznam — bez I/O
    infra/               # deep modules: store (soubory, ID, zámek, index),
                         # openrouter (překlad, embeddings, klíč), vectors (.vectors.json, kosinus)
  app/                   # skládání: kontext (projekt, nastavení, klient), směrování příkazů
cli/src/main.rs          # jen argumenty, tisk (text / --json) a kód ukončení
```

## Pravidla

- Slice smí importovat `shared/kernel`, `shared/infra`, vlastní soubory. **Nikdy jiný slice.**
  Potřebuje-li `add` totéž co `similar`, patří to do `shared/` (vektory) — ne import.
- Síť jen přes `shared/infra/openrouter` za traitem s podvrženou implementací pro testy;
  závislosti se předávají parametrem (kontext), žádný globální stav ani service locator.
- Duplicita ve 2 slices je OK; extrakce do `shared/` až při třetím výskytu a se schválením.
- Uvnitř slices plochý, explicitní kód; žádné vrstvy navíc, žádné traity s jednou
  implementací (výjimka: OpenRouter kvůli testům).
- Nerefaktoruj slices, kterých se úkol netýká.

## Vynucení

- `scripts/check_slice_imports.py` — importy napříč `features/` (pre-commit i CI).
- `scripts/check_line_limit.py` — 300 řádků na `.rs` (pre-commit i CI).
