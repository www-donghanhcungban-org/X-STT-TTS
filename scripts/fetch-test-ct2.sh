#!/usr/bin/env bash
# Multilingual Whisper Tiny for tests only. Verify every file before loading.
set -euo pipefail
base=https://huggingface.co/Systran/faster-whisper-tiny/resolve/d90ca5fe260221311c53c58e660288d3deb8d356
mkdir "${SPEECH_CT2_DIR:?set a dedicated test directory}"
cd "$SPEECH_CT2_DIR"
for file in config.json vocabulary.txt tokenizer.json model.bin; do
  curl --proto '=https' --retry 3 -fsSL "$base/$file" -o "$file"
done
sha256sum -c <<'SUMS'
a73a28cdfe1c43ccc7202fa333d1f89c202477271407ae9a7f19afa52039cac8  config.json
34ce3fe1c5041027b3f8d42912270993f986dbc4bb34cf27f951e34a1e453913  vocabulary.txt
fb7b63191e9bb045082c79fd742a3106a12c99513ab30df4a0d47fa6cb6fd0ab  tokenizer.json
dcb76c6586fc06cbdac6dd21f14cfd129cc4cdd9dce19bf4ffa62e59cbe6e6d1  model.bin
SUMS
