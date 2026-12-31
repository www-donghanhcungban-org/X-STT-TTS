#!/usr/bin/env bash
# run-tests.sh <part of a test name>...: run those tests. `cargo test` alone succeeds when a name
# matches nothing, so evidence that names a deleted test would stay green. This fails instead.
set -euo pipefail
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || { echo "Usage: run-tests.sh <part of a test name>..." >&2; exit 2; }
names="$(cargo test --quiet --locked -- --list 2>/dev/null)"
for name in "$@"; do
  grep -q -- "$name.*: test$" <<<"$names" || { echo "No test matches $name" >&2; exit 1; }
done
exec cargo test --quiet --locked -- "$@"
