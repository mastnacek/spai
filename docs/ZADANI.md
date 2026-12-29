# Zadání a návrh — spai

## Proč

SPAI úkoly dnes zapisují čtyři kopie stejné logiky: pi-spai (TS), herdr-spai (TS kanban),
sidebar v herdr (Rust, `spai_notes`) a ruční postup ve skillu Claude Code. Rozcházejí se
(sidebar neukládá štítky, prioritu ani termín; nikdo kromě pi nepíše `.index.json`) a ID se
opakovala (SPAI-009). `spai` je jediné jádro; agenti a UI ho jen volají.

## Kdo co volá

| volající | jak |
|---|---|
| Claude Code | skill `spai` → Bash `spai …`; plugin `cc-spai-tasks` hookem zakáže psát `docs/spai/*.md` ručně |
| pi | pi-spai nástroje volají `spai … --json` (`execFile`) |
| agy a další agenti | stejný skill, stejné příkazy |
| sidebar v herdr | později knihovna `spai-core` jako závislost místo kopie ve `spai_notes` |

## Příkazy (v1)

| příkaz | co dělá |
|---|---|
| `spai add "<text>" [--force]` | zápis záznamu: překlad do EN, vektor, kontrola podobných, soubor + index + vektor |
| `spai similar "<text>"` | jen kontrola podobných (nic nezapíše) — pro agenta před návrhem |
| `spai list [--status s] [--tag t] [--all]` | výpis, nejnovější první (česky); `--all` všechny projekty; stav jménem i symbolem |
| `spai show <id> [--lang en]` | jeden záznam (česky, i s českým tělem, je-li hotové; v hlavičce `(překlad)`; `--lang en` ukáže původní znění), `SPAI-007` / `spai-7` / `7`; `--json` i s tělem (`body` anglicky, `body_cs` česky nebo `null`, `body_cs_stale`), `log[]` (čas, zdroj, text záznamů z `## Log`) a `done_evidence` |
| `spai set <id> <status> [--evidence "<text>"]` | změna stavu pod zámkem (prefix řádku v těle, frontmatter, `.index.json`, DB; stejný stav = nic); `--evidence` (commit, výsledek brány) jen s `done` (jinak kód 2): zapíše do logu `done: <text>` a do frontmatteru `done_evidence`; `--source` je zdroj záznamu v logu |
| `spai log <id> "<text>" [--source s]` | průběh a předání uvnitř záznamu: pod zámkem připíše do těla sekci `## Log` (vytvoří se jednou, na konci) a do ní řádek `- YYYY-MM-DD HH:MM (<zdroj>) <text>` (místní čas, zdroj výchozí `spai`; víceřádkový text odsazen pod řádkem); text se ukládá, jak je (bez překladu, vektor se nemění, v DB se obnoví plný text); frontmatter a zbytek těla beze změny; neznámé ID kód 1 |
| `spai delete <id> [--dry-run]` | smaže záznam pod zámkem (soubor, řádek v `.index.json`, DB: záznam, vektory, FTS); ID se znovu nepoužije — index drží `lastId`, `add` počítá další ID z max(soubory, index, `lastId`); `--dry-run` jen vypíše; neexistující ID = kód 1 |
| `spai renumber <soubor> [--force] [--dry-run]` · `spai renumber --duplicates [--project p \| --all] [--dry-run]` | záznam s duplicitním ID dostane další volné ID (max ze souborů, indexu a `lastId`, plus 1; `lastId` vzroste), pod zámkem backlogu: přejmenuje soubor (datum a slug zůstanou, mění se jen ID), nadpis `# SPAI-NNN:`, klíč `id:` ve frontmatteru je-li, řádek indexu a řádky DB (záznam, vektory, FTS); neznámé klíče a tělo beze změny, verze a neznámé klíče indexu zůstanou. `blocked_by` jiných záznamů se přepíše jen když je jasné, že mířily na tento soubor (jeho ID nenesl žádný jiný soubor, tj. s `--force`); jinak zůstanou a vypíše se varování. ID, které není duplicitní, odmítne (kód 2, „ID není duplicitní“) bez `--force`. `--duplicates`: v každé skupině zůstane nejstarší soubor (datum v názvu, pak pořadí názvů), ostatní se přečíslují v tomto pořadí; vypíše `staré -> nové`; `--dry-run` jen vypíše a nic nezapíše (ani DB); `spai check` na `duplicate-id` ukazuje právě tento příkaz |
| `spai dep <id> <blokující-id> [--remove]` | závislost: záznam čeká na jiný záznam téhož backlogu (`blocked_by: [SPAI-003]` ve frontmatteru, `blockedBy` v `.index.json`); pod zámkem, sám na sebe nebo cyklus odmítne (kód 2, nic se nezapíše), neznámé ID kód 1; blokující záznam je vyřešený, je-li done či cancelled, nebo už neexistuje (varování); `add … --after <id>[,<id>]` založí záznam rovnou blokovaný |
| `spai ready [--all]` | jen `todo` a `waiting` záznamy, které nic otevřeného neblokuje, nejnovější první (jako `list`); `list` a `show` ukážou `blocked by SPAI-003`, `--json` má `blocked_by` a `open_blockers` |
| `spai check [--project <cesta> \| --all] [--fix]` | kontrola backlogů; nálezy s kódem, závažností (error/warning), projektem, souborem a českou zprávou: duplicitní ID, ID souboru ≠ nadpis, chybějící/neplatný frontmatter, neznámý stav (varování), symbol ≠ stav, chybějící řádek SPAI nebo jeho prefix ≠ stav, `blocked_by` na neexistující ID nebo cyklus, `.index.json` mimo soubory (chybí/přebývá řádek, jiný stav či titulek, `lastId` nižší než nejvyšší ID), anglický záznam bez `title_cs`, zbylé `pending`, záznam či vektor chybí v DB (varování). `--fix` pod zámkem opraví jen bezpečné (index ze souborů (`lastId` zůstane a vyroste), `spai_symbol` a prefix řádku SPAI podle stavu, chybějící řádek z titulku); nikdy nepřečísluje (to dělá `spai renumber --duplicates`), nepřejmenuje, nesmaže soubor, nemění stav, nevolá síť; zbytek vypíše s příkazem, který ho opraví (`spai reindex` pro `title_cs`, `pending`, DB); kód 4, zůstanou-li chyby |
| `spai search "<dotaz>" [--project p] [--limit n]` | vektor + FTS5 sloučené přes RRF, všechny projekty; bez klíče jen FTS (`check: text`) |
| `spai status [--all]` | počty podle stavu a kroky plánu; `--all` po projektech |
| `spai reindex [--all] [--dry-run] [--retranslate]` | přestaví `.index.json`, doplní chybějící vektory a překlady (názvy i česká těla); `--all` ve všech projektech; `--retranslate` přeloží znovu `title_cs` anglických záznamů (kromě těch s `## Původní znění`, kde je `title_cs` text uživatele) a všechna česká těla novým promptem, výstup má počty a volání |
| `spai projects` | seznam projektů s backlogem — pro výběr, kam záznam uložit |
| `spai help` | nápověda; `--json` = popis všech příkazů pro agenty |

Společné volby: `--json`, `--help`, `--project <cesta>` (jinak git kořen cwd). Kódy ukončení:
0 hotovo, 1 chyba, 2 špatné použití, 3 podobný záznam už existuje (`add`), 4 po `check` zůstaly chyby.

## Jazyk: ukládat anglicky, ukazovat česky

- **Agenti píšou anglicky** (rozhodnutí uživatele 2026-11-19): uživatel mluví česky, ale jeho
  zprávy agentům překládá plugin do angličtiny a odpovědi zpět do češtiny. Agent proto volá
  `spai add` rovnou s anglickým textem — to je běžná cesta a nepotřebuje překlad při zápisu.
- **Kanonický text** (titulek, první řádek, `.vectors.json`) je anglicky. Jen když vstup
  anglicky není (člověk píše česky přímo), `add` ho přeloží do angličtiny modelem
  `chat_model` a původní text uloží do sekce `## Původní znění`. SPAI tokeny (prefix,
  `@projekt`, `!priorita`, `@termín`, `:štítky:`) zůstávají doslova.
- **Názvy a příkazy se nepřekládají** (jako cc-prompt-translate): před překladem se do
  `<keep>…</keep>` obalí backtickové úseky, `spai <příkaz>` (všechny příkazy), přepínače `--x`,
  cesty a názvy souborů, URL, `SPAI-NNN` a jména (spai, herdr, pi, pi-spai, herdr-spai, Claude Code,
  Code Mode, UMA, OpenRouter, sidebar, kanban, SQLite, FTS5, git, worktree); bloky kódu a
  tabulky se chrání celé zástupkou. Značky `<keep>` po překladu zmizí; odpověď, která
  obalený výraz ztratila nebo změnila, se zamítne jako rozbitá zástupka. Systémový prompt
  přebírá pravidla cc-prompt-translate (`KEEP_TERM_RULE`, „DO NOT translate CLI commands…“)
  a glosář (`sidebar -> sidebar`).
- **České tělo (jen pro zobrazení):** anglické tělo zůstává v souboru; jeho překlad je odvozená
  cache v DB (tabulka `body_cs`: záznam + hash přeloženého anglického textu). Překládá se tělo bez
  řádku SPAI (titulek má `title_cs`) a bez sekcí `## Log` a `## Původní znění`, po
  řádcích (nadpisy, položky seznamu a zaškrtávací políčka `- [ ]` / `- [x]` zůstanou přesně,
  kód a tabulky se nepřekládají). Hash se bere z překládaného textu, takže `log` a `set` cache
  nezastarají; úprava textu ano (`body_cs_stale`, text výstupu pak ukáže angličtinu). Plní ji
  `reindex` (jen při změně hashe) a `add` se sítí; bez sítě se kopie udělá později.
- **Česky pro zobrazení:** `add` se sítí přeloží titulek z angličtiny do češtiny a uloží ho do
  frontmatteru `title_cs` — překlad je součástí záznamu, zobrazení (`list`, `show`, sidebar)
  už síť nepotřebuje. Bez sítě `pending: [translate_cs]`, doplní `reindex`.
- **Úprava českého titulku** (sidebar): nový text jde do `title_cs`, anglický `title`, nadpis
  a SPAI řádek zůstanou a do `pending` přibude `retitle_en`. `reindex` přeloží `title_cs`
  do angličtiny a přepíše `title`, nadpis a text SPAI řádku (prefix a metadata ponechá);
  `title_cs` se nemění.
- **`reindex` píše do souborů `*.md` jen tyto případy** (pod zámkem store, jen se sítí a klíčem;
  selže-li překlad, soubor i token zůstanou): `translate_en` (přepíše `title`, nadpis a SPAI
  řádek, původní řádek jde do `## Původní znění`, `title_cs` = původní český titulek,
  `lang: en`, název souboru se nemění), `retitle_en`, `translate_cs`, `embed` (jen odebere
  token, vektor je v databázi) a anglický záznam bez `title_cs` (starší záznamy pi-spai: přidá se
  jen klíč). Starý český záznam bez `lang` zůstává; vyřešené tokeny mizí z `pending`, prázdný
  klíč se smaže. Neznámé klíče a zbytek těla zůstávají. Druhý běh nic nedělá.
- Kompatibilita: nové klíče frontmatteru pi-spai i sidebar zachovávají (neznámé klíče se nesmí
  ztratit — sidebar `extra_frontmatter`).

## Vektory a podobnost

- **Centrální SQLite** (rozhodnutí uživatele 2026-11-19): `%LOCALAPPDATA%\spai\index.db`
  (jinou určí `SPAI_DB`) — záznamy všech projektů, anglický text a vektor každého záznamu,
  fulltext (FTS5). Je to **odvozená cache**: zdroj pravdy jsou soubory `*.md`, databázi jde
  smazat a `spai reindex --all` ji postaví znovu. spai `.vectors.json` nepíše; ty, které
  zapsal sidebar, jsou z českých titulků a nepoužijí se. Sidebar později čte databázi přes
  knihovnu `spai-core`.
- Model `embedding_model` (dnes `qwen/qwen3-embedding-8b`), text vektoru
  `"<Type>: <English title> [<tags>]"`; u starého českého záznamu se anglický titulek přeloží
  a uloží jen do databáze, soubor se nemění.
- `add` i `similar` porovnají nový vektor se **všemi backlogy ze seznamu projektů** (ne jen
  s aktuálním); nad prahem `similarity_threshold` `add` nezapíše, vrátí kandidáty (projekt,
  ID, český titulek, skóre) a kód 3. Agent je ukáže uživateli a ten rozhodne: `--force`
  uloží i tak, jinak nic.
- **Práhy z kalibrace** (rozhodnutí uživatele 2026-11-20, `spai calibrate` nad 325 záznamy,
  52 650 dvojic): `similarity_threshold: 85` = duplicita (`add` nezapíše, kód 3),
  `related_threshold: 80` = příbuzné (jen informativně, zápis neblokuje). Pod 0,80 jsou hlavně
  záznamy se stejnou šablonou titulku (lístky Notes, code review), ne duplicity. Oba klíče
  v `spai-settings.json`; sidebar při uložení nastavení `related_threshold` zahodí, proto má
  spai výchozí hodnotu 80.

## Projekty

Seznam projektů nezávisí na běhu pi. Čtyři zdroje se slučují podle normalizované cesty (lomítka
dopředu, bez ohledu na velikost písmen na Windows): cwd, `~/.pi/agent/pi-projects-cache.json`
(`projects[].name`, `.path`; z něj je jméno, jinak jméno složky), projekty se záznamy v DB
(`records.project_root`) a vlastní prohledání. Prohledání bere `roots`, `maxDepth` (5),
`excludedPaths` a `rescanIntervalMinutes` (30) z `~/.pi/agent/pi-projects.json`; bez `roots`
se neprohledává. Projekt = složka s `docs/spai/` (nebo `.pi/spai/`), v níž je `.md` nebo
`.index.json`; přeskakuje `node_modules`, `target`, `dist`, skryté složky a `docs/spai`. Výsledek
je v tabulce `scanned_projects` (`path, name, source, last_seen`), čas běhu v `meta`; znovu se
hledá, až je starší než interval, nebo s `spai projects --rescan`. `spai projects --json` dá
`projects[]` (`name, path, records, vectors, sources[]`; `with_vector` zůstává pro sidebar)
a `scanned_at`, `scan_ms`. Seznam používá `--all`, token `@projekt` i `--project <jméno>`;
agent nabídne výběr a zapíše `spai add --project <cesta>`.

## Bez sítě

Zápis nikdy nezávisí na síti. Bez klíče nebo připojení `add` uloží text, jak je, označí, 
co chybí (`pending`: `translate_en` u neanglického vstupu, `translate_cs`, `retitle_en`, `embed`) a varuje; `reindex` to později doplní. Kontrola podobných se
v tom případě udělá jen textově (stejný titulek).

## Nastavení a klíč

Sdílené se sidebarem: `%APPDATA%\herdr\plugins\config\pi.herdr-sidebar\spai-settings.json`
(nebo `HERDR_PLUGIN_CONFIG_DIR`, jinak `~/.pi/agent/spai-settings.json`). Klíč v pořadí:
`OPENROUTER_API_KEY`, `spai-settings.json` → `api_key`, `~/.pi/agent/auth.json` (openrouter).

## Fáze

1. Kostra, hooky, brána.
2. `shared/kernel`: syntaxe (prefixy, metadata, plán) a model záznamu; testy proti korpusu
   pi-spai.
3. `shared/infra/store`: čtení a zápis souborů, ID, zámek, `.index.json`.
4. `shared/infra/openrouter`, `vectors`, seznam projektů; `reindex --all` a kalibrace prahu
   (pořadí změněno 2026-11-19: nejdřív síť, aby se neukládaly nepřeložené záznamy).
5. Příkazy: `add` (překlad, kontrola podobných napříč projekty, zápis), `similar`, `projects`,
   `list`, `show`, `set`, `delete`, `status`, `search`.
6. Napojení: skill pro všechny agenty, hook v `cc-spai-tasks`, pi-spai přes CLI, sidebar na
   knihovnu.
