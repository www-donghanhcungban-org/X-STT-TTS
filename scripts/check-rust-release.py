"""Verify the compiler pin against Rust's stable manifest before publication."""
import re
import subprocess
import sys
import tomllib
from pathlib import Path


def check(toolchain: str, manifest: str) -> str:
    pinned = tomllib.loads(toolchain)["toolchain"]["channel"]
    stable = tomllib.loads(manifest)["pkg"]["rustc"]["version"].split()[0]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", stable) or pinned != stable:
        raise ValueError(f"Rust pin {pinned!r} differs from stable {stable!r}")
    return stable


if __name__ == "__main__":
    if len(sys.argv) > 2:
        raise SystemExit("Usage: python3 scripts/check-rust-release.py [release-tag]")
    toolchain = (
        subprocess.check_output(
            ["git", "show", "--end-of-options", sys.argv[1] + ":rust-toolchain.toml"], text=True
        )
        if len(sys.argv) == 2
        else Path("rust-toolchain.toml").read_text()
    )
    manifest = subprocess.check_output(
        ["curl", "--fail", "--silent", "--show-error", "--proto", "=https", "--max-time", "30",
         "--retry", "2", "https://static.rust-lang.org/dist/channel-rust-stable.toml"],
        text=True,
    )
    print("Rust stable", check(toolchain, manifest))
