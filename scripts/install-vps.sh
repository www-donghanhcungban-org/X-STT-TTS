#!/usr/bin/env bash
# Install or update the speech server on this machine with Docker Compose. Run it again to update.
# Usage: bash scripts/install-vps.sh [--domain voice.example.org]
#   Without a domain the server listens on 127.0.0.1:8766 only, for an application on this machine.
#   With a domain, Caddy also serves it over HTTPS. Point the domain at this machine first and open ports 80 and 443.
set -euo pipefail
cd "$(dirname "$0")/.."

domain=
case "${1:-}" in
  "") ;;
  --domain) domain=${2:?--domain needs a name such as voice.example.org} ;;
  *) echo "Unknown option $1. See the top of $0" >&2; exit 2 ;;
esac
if [ -n "$domain" ] && ! [[ $domain =~ ^([a-z0-9]([a-z0-9-]*[a-z0-9])?\.)+[a-z]{2,}$ ]]; then
  echo "Not a domain name: $domain" >&2
  exit 2
fi
if ! docker compose version >/dev/null 2>&1; then
  echo "Docker with Compose v2 is missing. Install it first: https://docs.docker.com/engine/install/" >&2
  exit 1
fi

# Settings live next to compose.yaml. An existing file is never changed, so keys and tuning survive an update.
settings=.env.speech.local
if [ ! -e "$settings" ]; then
  key=$(od -An -N32 -tx1 /dev/urandom | tr -d ' \n')
  (
    umask 077
    cat >"$settings" <<EOF
SPEECH_API_KEY=$key
SPEECH_PROFILE=compact
SPEECH_ENGLISH_STT=tinyasr
SPEECH_THREADS=1
SPEECH_PARALLEL=$(nproc)
SPEECH_QUEUE=32
SPEECH_RATE_PER_MINUTE=6000
EOF
  )
  echo "Created $settings with a new key"
fi

# The domain is remembered, so an update needs no option.
if [ -n "$domain" ]; then
  sed -i '/^SPEECH_DOMAIN=/d' "$settings"
  echo "SPEECH_DOMAIN=$domain" >>"$settings"
else
  domain=$(sed -n 's/^SPEECH_DOMAIN=//p' "$settings")
fi
files=(-f compose.yaml)
if [ -n "$domain" ]; then
  files+=(-f compose.https.yaml)
fi
docker compose --env-file "$settings" "${files[@]}" up --build --detach --wait --wait-timeout 900

echo "The speech server is ready"
if [ -n "$domain" ]; then
  echo "Address for the application: https://$domain"
else
  echo "Address for the application: http://127.0.0.1:8766"
fi
echo "The key is SPEECH_API_KEY in $PWD/$settings. Do not post it anywhere"
