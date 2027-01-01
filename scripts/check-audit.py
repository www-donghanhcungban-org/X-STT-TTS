"""Require documented, unexpired exceptions for every cargo-audit ignore."""
import re
import tomllib
from datetime import UTC, date, datetime
from pathlib import Path


def check(source: str, today: date) -> None:
    ignored = tomllib.loads(source)["advisories"]["ignore"]
    for advisory in ignored:
        match = re.search(
            rf'^\s*"{re.escape(advisory)}",\s*# cve=(?:CVE-\d{{4}}-\d+|GHSA-[\w-]+)'
            r" approved_by=\S+ expires=(\d{4}-\d{2}-\d{2}) reason=\S+\s*$",
            source, re.MULTILINE,
        )
        if not match:
            raise ValueError(f"{advisory}: missing exception metadata")
        if date.fromisoformat(match[1]) < today:
            raise ValueError(f"{advisory}: exception expired on {match[1]}")


if __name__ == "__main__":
    check(Path(".cargo/audit.toml").read_text(), datetime.now(UTC).date())
