#!/usr/bin/env python3
"""No Rust file over 300 lines (tests included).

Run from the project root: uv run --no-project python scripts/check_line_limit.py
"""
import pathlib
import sys

LIMIT = 300
SKIP = {"target", ".git"}

for stream in (sys.stdout, sys.stderr):
    if hasattr(stream, "reconfigure"):
        stream.reconfigure(encoding="utf-8")

over = []
for f in pathlib.Path.cwd().rglob("*.rs"):
    if set(f.parts) & SKIP:
        continue
    n = len(f.read_text(encoding="utf-8", errors="ignore").splitlines())
    if n > LIMIT:
        over.append((n, f.relative_to(pathlib.Path.cwd()).as_posix()))
for n, f in sorted(over, reverse=True):
    print(f"PŘES LIMIT {LIMIT}: {f} ({n} řádků)")
if over:
    sys.exit(1)
print(f"Všechny .rs soubory mají nejvýš {LIMIT} řádků.")
