#!/usr/bin/env bash
# Install the user service. Optional argument: a CUDA build of the same revision.
set -euo pipefail
umask 077
if [[ $# -gt 1 || ( $# == 1 && ( ! -f $1 || ! -x $1 ) ) ]]; then
  echo "Usage: $0 [path/to/xspeech-cuda]" >&2
  exit 2
fi
if [[ $# == 1 ]]; then cuda=$(realpath "$1"); fi
cd "$(dirname "$0")/.."
root="$HOME/.local/share/xspeech"
settings="$HOME/.config/xspeech/server.env"
units="$HOME/.config/systemd/user"
mkdir -p "$root/bin" "$root/models" "$(dirname "$settings")" "$units"
command -v ffmpeg >/dev/null
systemctl --user show-environment >/dev/null
exec 9>"$root/install.lock"
flock -n 9 || { echo "Another installation is running" >&2; exit 1; }
bash scripts/fetch-sherpa.sh
cargo build --release --locked --bin xspeech
if [[ ! -e $settings ]]; then
  key=$(openssl rand -hex 32)
  (set -C; printf 'SPEECH_API_KEY=%s\nSPEECH_PROFILE=compact\nSPEECH_HOST=127.0.0.1\nSPEECH_PORT=8766\n' "$key" > "$settings")
fi
# Use systemd to parse the environment file without evaluating shell commands.
# Always provision the CPU fallback even when CUDA is installed.
systemd-run --user --wait --pipe --collect --working-directory="$root" \
  --property="EnvironmentFile=$settings" bash "$PWD/scripts/serve-local.sh" models "$PWD/target/release/xspeech"
replace_file() {
  install -m "$3" "$1" "$2.new"
  mv -fT "$2.new" "$2"
}
replace_file target/release/xspeech "$root/bin/xspeech-cpu" 700
if [[ $# == 1 ]]; then
  replace_file "$cuda" "$root/bin/xspeech-cuda" 700
elif [[ -f $root/bin/xspeech-cuda ]]; then
  # Never launch a stale CUDA build after a CPU-only update.
  mv -fT "$root/bin/xspeech-cuda" "$root/bin/xspeech-cuda.previous"
fi
replace_file scripts/serve-local.sh "$root/bin/serve" 700
replace_file deploy/xspeech.service "$units/xspeech.service" 600
systemctl --user daemon-reload
systemctl --user enable xspeech.service
systemctl --user restart xspeech.service
for _ in {1..60}; do
  if systemd-run --user --quiet --wait --pipe --collect --property="EnvironmentFile=$settings" \
      "$root/bin/xspeech-cpu" healthcheck 2>/dev/null; then
    systemctl --user is-active xspeech.service
    exit 0
  fi
  sleep 1
done
echo "Readiness timeout. See journalctl --user -u xspeech.service" >&2
exit 1
