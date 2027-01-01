#!/usr/bin/env bash
# Exercise device selection without needing CUDA or any weights.
set -euo pipefail
launcher="$PWD/scripts/serve-local.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
mkdir bin ct2
touch ct2/model.bin
export PATH="$PWD/bin:$PATH" SPEECH_PROFILE=compact XSPEECH_GPU=auto
unset SPEECH_ENGLISH_STT
printf '%s\n' '#!/bin/bash' 'echo "GPU 0: fixture"' > bin/nvidia-smi
cat > bin/xspeech-cpu <<'CPU'
#!/bin/bash
set -eu
[[ -z ${SPEECH_DEVICE:-} && -z ${SPEECH_CT2_DIR:-} && ${SPEECH_ENGLISH_STT:-} != ct2 ]]
echo "cpu $1"
CPU
cat > bin/xspeech-cuda <<'GPU'
#!/bin/bash
set -eu
[[ $SPEECH_DEVICE == cuda && $SPEECH_CT2_DIR == "$PWD/ct2" ]]
echo "cuda ${SPEECH_ENGLISH_STT:-default}"
exit "${FAIL:-0}"
GPU
chmod +x bin/*
[[ $(bash "$launcher") == 'cuda ct2' ]]
[[ $(SPEECH_PROFILE=bilingual bash "$launcher") == 'cuda default' ]]
[[ $(XSPEECH_GPU=off bash "$launcher") == 'cpu serve' ]]
[[ $(SPEECH_PROFILE=vi-cpu bash "$launcher") == 'cpu serve' ]]
[[ $(SPEECH_ENGLISH_STT=tinyasr bash "$launcher") == 'cpu serve' ]]
[[ $(FAIL=1 bash "$launcher") == $'cuda ct2\ncpu serve' ]]
[[ $(SPEECH_ENGLISH_STT=ct2 bash "$launcher" models bin/xspeech-cpu) == 'cpu models' ]]
rm ct2/model.bin
[[ $(bash "$launcher") == 'cpu serve' ]]
