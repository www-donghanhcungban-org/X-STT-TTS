#!/usr/bin/env bash
# Build the small FFmpeg of the image: audio only, one program, pipes only, no network and no video.
# Debian's package brings about a hundred libraries that the server never uses, some with open CVEs.
# Usage: bash scripts/build-ffmpeg.sh <source directory> <output directory>
# Needs a C compiler, make, nasm (x86-64), xz and libmp3lame-dev, libopus-dev, pkg-config.
set -euo pipefail

version=8.1.4
# From a tarball whose signature was good: FCF986EA15E6E293A5644F10B4322F04D67658D8.
digest=8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac
work="${1:?source directory}"
output="$(realpath --canonicalize-missing "${2:?output directory}")"

mkdir -p "$work" "$output"
cd "$work"
name="ffmpeg-$version.tar.xz"
if [ ! -f "$name" ]; then
  curl --fail --silent --show-error --location --retry 3 --retry-all-errors --connect-timeout 20 --max-time 180 --output "$name.part" \
    "https://ffmpeg.org/releases/$name"
  mv "$name.part" "$name"
fi
echo "$digest  $name" | sha256sum --check --quiet
tar --extract --xz --file "$name"
cd "ffmpeg-$version"

# The containers of src/audio.rs and the audio that they usually hold. `xspeech smoke` writes WebM.
./configure \
  --disable-everything --disable-autodetect --disable-network --disable-doc --disable-debug \
  --disable-ffplay --disable-ffprobe --disable-avdevice --disable-swscale \
  --enable-libmp3lame --enable-libopus \
  --extra-cflags="-fstack-protector-strong -D_FORTIFY_SOURCE=2" \
  --extra-ldflags="-Wl,-z,relro,-z,now" \
  --enable-protocol=pipe \
  --enable-demuxer=wav,mp3,ogg,flac,matroska,mov,aac,pcm_s16le \
  --enable-muxer=mp3,pcm_s16le,webm \
  --enable-parser=aac,aac_latm,ac3,amr,flac,gsm,mpegaudio,opus,vorbis \
  --enable-decoder=aac,aac_latm,ac3,adpcm_ima_wav,adpcm_ms,alac,amrnb,amrwb,eac3,flac,mp2,mp3 \
  --enable-decoder=adpcm_g722,adpcm_g726,adpcm_ima_qt,gsm,gsm_ms \
  --enable-decoder=opus,speex,vorbis,pcm_alaw,pcm_mulaw,pcm_u8,pcm_s8,pcm_s16le,pcm_s16be \
  --enable-decoder=pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32le,pcm_f32be,pcm_f64le,pcm_f64be \
  --enable-encoder=pcm_s16le,libmp3lame,libopus \
  --enable-filter=aformat,anull,aresample,atempo,atrim
make -j"$(nproc)" ffmpeg
install -m 755 ffmpeg "$output/ffmpeg"
install -m 644 COPYING.LGPLv2.1 "$output/COPYING.LGPLv2.1"
