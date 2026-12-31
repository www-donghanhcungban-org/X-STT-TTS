#!/usr/bin/env bash
# Property-based contract test: the compiled server, with fake models, against docs/openapi.json.
# Needs uvx (uv). The version is pinned, the seed is fixed.
#
# Two checks do not apply. The key is checked before the method, so an unsupported method without
# a key is 401. Voices and models depend on the running profile, so a well-formed name can still
# be refused with 422.
set -euo pipefail
cd "$(dirname "$0")/.."

export SPEECH_API_KEY=contract-fuzz-key-contract-fuzz-key SPEECH_RATE_PER_MINUTE=100000
export SPEECH_HOST=127.0.0.1 SPEECH_PORT="${FUZZ_PORT:-18790}"
address="http://127.0.0.1:$SPEECH_PORT"
work="$(mktemp -d)"

cargo build --quiet --locked --bin fake_server
target/debug/fake_server >/dev/null 2>"$work/server.log" &
server=$!
trap 'kill "$server" 2>/dev/null || true; rm -r "$work"' EXIT

ready=
for _ in $(seq 100); do
  # The process must be ours: another server on the same port would be tested instead.
  kill -0 "$server" 2>/dev/null || { cat "$work/server.log" >&2; exit 1; }
  if curl --silent --fail --noproxy '*' "$address/readyz" >/dev/null; then ready=1; break; fi
  sleep 0.1
done
[ -n "$ready" ] || { echo "The server did not start" >&2; exit 1; }

project="$PWD"
cd "$work"
uvx --from schemathesis==4.36.5 schemathesis run "$project/docs/openapi.json" --url "$address" \
  --header "Authorization: Bearer $SPEECH_API_KEY" --max-examples 40 --seed 1 \
  --exclude-checks unsupported_method,positive_data_acceptance

if grep -q '"status":5' server.log; then
  echo "The server answered 5xx" >&2
  exit 1
fi
