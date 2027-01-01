#!/usr/bin/env bash
# Exercise the same subject check as commit-msg without relying on Git's merge state.
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/check-commits.sh --message "fix(api)!: $(printf '%090d' 0)" 2>/dev/null && exit 1
bash scripts/check-commits.sh --message "fix(api)!: $(printf '%089d' 0)"
if bash scripts/check-commits.sh --message "missing prefix" 2>/dev/null; then
  exit 1
fi

python3 - <<'PY'
from datetime import date
from runpy import run_path

check = run_path("scripts/check-audit.py")["check"]
source = """[advisories]
ignore = [
    "RUSTSEC-2026-0000", # cve=GHSA-xxxx-yyyy-zzzz approved_by=owner expires=2027-03-31 reason=test
]
"""
last_day = date(2027, 3, 31)
check(source, last_day)
for fixture, day in [
    (source, date(2027, 4, 1)),
    (source.replace("approved_by=owner ", ""), last_day),
    (source.replace("2027-03-31", "2027-02-31"), last_day),
]:
    try:
        check(fixture, day)
    except ValueError:
        continue
    raise AssertionError("invalid exception accepted")
PY
