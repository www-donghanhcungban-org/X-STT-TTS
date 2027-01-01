#!/usr/bin/env bash
# The systemd user service runs from the private installation directory.
set -eu
export PATH="$PATH:/usr/lib/wsl/lib"
unset SPEECH_CT2_DIR SPEECH_DEVICE
profile=${SPEECH_PROFILE:-compact}
if [[ ${1:-} == models ]]; then
  if [[ ${SPEECH_ENGLISH_STT:-} == ct2 ]]; then export SPEECH_ENGLISH_STT=whisper; fi
  exec "$2" models
fi
if [[ ${XSPEECH_GPU:-auto} != off && $profile != vi-cpu && ${SPEECH_ENGLISH_STT:-} != tinyasr &&
      -x bin/xspeech-cuda && -r ct2/model.bin ]] &&
    timeout 8 nvidia-smi -L 2>/dev/null | grep -q '^GPU '; then
  gpu_stt=${SPEECH_ENGLISH_STT:-}
  if [[ $profile == compact ]]; then gpu_stt=ct2; fi
  (
    export LD_LIBRARY_PATH="$PWD/lib:/usr/lib/wsl/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    export SPEECH_CT2_DIR="$PWD/ct2" SPEECH_DEVICE=cuda
    SPEECH_ENGLISH_STT="$gpu_stt" exec bin/xspeech-cuda serve
  ) &
  child=$!
  trap 'kill -TERM "$child" 2>/dev/null || true; wait "$child" || true; exit 0' TERM INT
  if wait "$child"; then exit 0; fi
  trap - TERM INT
  echo "CUDA process failed, restarting on CPU" >&2
fi
if [[ ${SPEECH_ENGLISH_STT:-} == ct2 ]]; then export SPEECH_ENGLISH_STT=whisper; fi
exec bin/xspeech-cpu serve
