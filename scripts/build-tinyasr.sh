#!/usr/bin/env bash
# Build libtinyasr.so from a pinned commit. Needs git and Rust 1.85 or newer.
# Usage: bash scripts/build-tinyasr.sh [output directory, default "models"]
set -euo pipefail

commit=c2e03f26442ab2e4b9e14c3919a85eede2f86d84
output=${1:-models}
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

# The repository also carries every language model. Fetch only the source.
git clone --quiet --filter=blob:none --no-checkout https://github.com/dkaraush/tinyasr.git "$work"
git -C "$work" sparse-checkout set --cone src include
git -C "$work" checkout --quiet "$commit"
test "$(git -C "$work" rev-parse HEAD)" = "$commit"
(cd "$work" && cargo rustc --release --features c-api --crate-type cdylib)
mkdir -p "$output"
install -m 0644 "$work/target/release/libtinyasr.so" "$output/libtinyasr.so"
echo "Installed $output/libtinyasr.so"
