#!/usr/bin/env python3
"""Zákaz importů napříč slices — jazykově nezávislý textový check.

Auto-detekce: najde všechny adresáře `**/features/*/` (slice = podadresář
features/). Uvnitř každého slice hledá řádky odkazující na sourozenecký slice
(`features/<jiný>`), omezené na importní konstrukce (import/from/require/use).

Nula závislostí, nula konfigurace. Spuštění z kořene projektu:
    uv run --no-project python scripts/check_slice_imports.py
Volitelné výjimky: scripts/slice-import-exceptions.txt — řádky ve tvaru
`features/<slice_a> -> features/<slice_b>  # důvod, dokdy` (schvaluje člověk).
"""
import pathlib
import re
import sys

for stream in (sys.stdout, sys.stderr):
    if hasattr(stream, "reconfigure"):
        stream.reconfigure(encoding="utf-8")  # Windows konzole jinak komolí češtinu

ROOT = pathlib.Path.cwd()
SKIP_DIRS = {".git", "node_modules", ".venv", "venv", "dist", "build", "target",
             "__pycache__", ".next", "coverage", ".pytest_cache"}
CODE_SUFFIXES = {".py", ".ts", ".tsx", ".js", ".jsx", ".kt", ".kts", ".rs",
                 ".go", ".java", ".swift", ".vue", ".svelte"}
IMPORT_LINE = re.compile(r"^\s*(import\b|from\b|export\s+.*\bfrom\b|.*\brequire\s*\(|use\s+crate)")


def find_feature_roots() -> list[pathlib.Path]:
    roots = []
    for p in ROOT.rglob("features"):
        if p.is_dir() and not (set(p.parts) & SKIP_DIRS):
            roots.append(p)
    return roots


def load_exceptions() -> set[tuple[str, str]]:
    f = ROOT / "scripts" / "slice-import-exceptions.txt"
    pairs = set()
    if f.exists():
        for ln in f.read_text(encoding="utf-8").splitlines():
            ln = ln.split("#")[0].strip()
            m = re.match(r"features/(\S+)\s*->\s*features/(\S+)", ln)
            if m:
                pairs.add((m.group(1), m.group(2)))
    return pairs


def main() -> None:
    exceptions = load_exceptions()
    fail = 0
    roots = find_feature_roots()
    if not roots:
        print("Žádný features/ adresář nenalezen — check přeskočen.")
        return
    for root in roots:
        slices = [d for d in root.iterdir() if d.is_dir() and not d.name.startswith("_")]
        names = {d.name for d in slices}
        for sl in slices:
            siblings = sorted(names - {sl.name})
            if not siblings:
                continue  # jediný slice, není co kontrolovat
            # importy jsou path-style (features/x), dotted (features.x) i Rust (features::x)
            pattern = re.compile(r"features(?:[./]|::)(%s)\b" % "|".join(
                re.escape(n) for n in siblings))
            for f in sl.rglob("*"):
                if not f.is_file() or f.suffix not in CODE_SUFFIXES:
                    continue
                if set(f.parts) & SKIP_DIRS:
                    continue
                try:
                    lines = f.read_text(encoding="utf-8", errors="ignore").splitlines()
                except OSError:
                    continue
                for i, line in enumerate(lines, 1):
                    if not IMPORT_LINE.match(line):
                        continue
                    m = pattern.search(line)
                    if m and (sl.name, m.group(1)) not in exceptions:
                        print(f"CROSS-SLICE: {f.relative_to(ROOT)}:{i}: "
                              f"{sl.name} -> {m.group(1)}: {line.strip()}")
                        fail = 1
    if fail:
        sys.exit(1)
    print("OK: žádné importy napříč slices.")


if __name__ == "__main__":
    main()
