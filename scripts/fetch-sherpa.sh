#!/usr/bin/env bash
# Download the static Sherpa-ONNX library that Cargo links, and verify its SHA-256.
# Usage: bash scripts/fetch-sherpa.sh
set -euo pipefail

version=1.13.8
output="$(dirname "$0")/../.native"
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)
    platform=linux-x64
    digest=e1fdc5b67530e15741ef897fa5ffff297056f3bf0c6d829a27af9225a4c4b5a6
    ;;
  Linux-aarch64)
    platform=linux-aarch64
    digest=77983e3cf29aa60f2e531d249dbd01d15596530550c8db2e9e02fc6a655da6bb
    ;;
  *)
    echo "No pinned Sherpa-ONNX library for $(uname -s) $(uname -m)" >&2
    exit 1
    ;;
esac
name="sherpa-onnx-v$version-$platform-static-lib.tar.bz2"
mkdir -p "$output"
if [ ! -f "$output/$name" ]; then
  curl --fail --silent --show-error --location --retry 3 --output "$output/$name.part" \
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/v$version/$name"
  mv "$output/$name.part" "$output/$name"
fi
if ! echo "$digest  $output/$name" | sha256sum --check --quiet; then
  echo "SHA-256 mismatch. Delete $output/$name and try again" >&2
  exit 1
fi
echo "Verified $name"
