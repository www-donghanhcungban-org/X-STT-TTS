FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979 AS ffmpeg
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl gcc libc6-dev libmp3lame-dev libopus-dev make nasm pkg-config xz-utils \
    && rm -rf /var/lib/apt/lists/*
COPY scripts/build-ffmpeg.sh /
RUN bash /build-ffmpeg.sh /build /out

FROM rust:1-slim-trixie@sha256:80ef3a39857119e38e07dec5b547e64e0834a0454a94786fd3b4addf82d18f97 AS build
RUN apt-get update && apt-get install -y --no-install-recommends bzip2 ca-certificates curl g++ \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY scripts/fetch-sherpa.sh scripts/
RUN bash scripts/fetch-sherpa.sh
COPY . .
# Keep rustup from installing the development components in the builder.
RUN mv rust-toolchain.toml /tmp/ \
    && test "$(rustc --version | cut -d' ' -f2)" = "$(awk -F'"' '/^channel = / {print $2}' /tmp/rust-toolchain.toml)" \
    && cargo build --release --locked --bin xspeech

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
ENV SPEECH_MODELS=/models SPEECH_HOST=0.0.0.0
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libmp3lame0 libopus0 libstdc++6 \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --uid 10001 --create-home speech \
    && install -d -o speech -g speech /models
COPY LICENSE NOTICE /usr/share/doc/xspeech/
COPY --from=ffmpeg /out/COPYING.LGPLv2.1 /usr/share/doc/ffmpeg/
COPY --from=ffmpeg /out/ffmpeg /usr/local/bin/ffmpeg
COPY --from=build /src/target/release/xspeech /usr/local/bin/xspeech
USER speech
WORKDIR /home/speech
EXPOSE 8766
STOPSIGNAL SIGTERM
CMD ["xspeech"]
