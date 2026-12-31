#!/usr/bin/env bash
# Check that a small FFmpeg reads what callers send and does what the server and `xspeech smoke` ask.
# The full FFmpeg on PATH makes the samples. The rest of the line is the command under test.
# Usage: bash scripts/check-image-audio.sh docker run --rm -i --network none <image> ffmpeg
set -euo pipefail

[ "$#" -gt 0 ] || { echo "Which FFmpeg?" >&2; exit 2; }
samples="$(mktemp -d)"
trap 'rm -r "$samples"' EXIT
formats=wav,mp3,ogg,flac,matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,aac # src/audio.rs
wrong=0

# <name> <bytes on standard input>: two seconds, give or take what a codec pads.
expect() {
  local size
  size=$(wc -c)
  echo "$1 $size"
  if [ "$size" -lt "$2" ] || [ "$size" -gt "$3" ]; then
    echo "$1: expected $2 to $3 bytes" >&2
    wrong=1
  fi
}

# <file> <encoder options>
reads() {
  local file="$samples/$1"
  shift
  ffmpeg -nostdin -v error -f lavfi -i sine=440:d=2 -f lavfi -i testsrc=d=2:s=64x64 -map 0:a "$@" "$file"
  "${under_test[@]}" -v error -xerror -format_whitelist "$formats" -i pipe:0 -map 0:a:0 -t 301 \
    -ar 16000 -ac 1 -f s16le pipe:1 < "$file" > "$samples/raw" || true
  expect "${file##*/}" 60000 68000 < "$samples/raw"
}

under_test=("$@")
reads pcm.wav
reads mulaw.wav -c:a pcm_mulaw
reads alaw.wav -c:a pcm_alaw
reads float.wav -c:a pcm_f32le
reads ima.wav -c:a adpcm_ima_wav
reads g722.wav -c:a adpcm_g722 -ar 16000
reads g726.wav -c:a adpcm_g726 -ar 8000
reads gsm.wav -c:a libgsm_ms -ar 8000
reads mp3.mp3
reads opus.ogg -c:a libopus
reads vorbis.ogg -c:a libvorbis
reads speex.ogg -c:a libspeex -ar 16000
reads flac.flac
reads aac.aac -c:a aac
reads opus.webm -c:a libopus
reads vorbis.webm -c:a libvorbis
reads aac.mkv -c:a aac
reads ac3.mkv -c:a ac3
reads aac.m4a -c:a aac -movflags faststart
reads fragments.mp4 -c:a aac -movflags frag_keyframe+empty_moov
reads alac.m4a -c:a alac -movflags faststart
reads ima.mov -c:a adpcm_ima_qt -movflags faststart
reads video.mp4 -map 1:v -c:a aac -c:v libx264 -movflags faststart
reads video.webm -map 1:v -c:a libopus -c:v libvpx

# One second of silence at half speed to MP3, then to the WebM of `xspeech smoke`, then back.
head -c 48000 /dev/zero | "$@" -v error -f s16le -ar 24000 -ac 1 -i pipe:0 -af atempo=0.5 \
  -c:a libmp3lame -b:a 128k -f mp3 pipe:1 > "$samples/slow.mp3" || true
"$@" -v error -i pipe:0 -c:a libopus -f webm pipe:1 < "$samples/slow.mp3" > "$samples/slow.webm" || true
"$@" -v error -i pipe:0 -ar 16000 -ac 1 -f s16le pipe:1 < "$samples/slow.webm" > "$samples/raw" || true
expect "speech at half speed" 60000 68000 < "$samples/raw"
exit "$wrong"
