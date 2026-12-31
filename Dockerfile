FROM rust:1-slim-bookworm@sha256:caa025454039d15b7ee1b7b546feda744fd691614fb9a9299c92b33459e0d7de AS build
RUN apt-get update && apt-get install -y --no-install-recommends bzip2 ca-certificates curl g++ \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY scripts/fetch-sherpa.sh scripts/
RUN bash scripts/fetch-sherpa.sh
COPY . .
RUN cargo build --release --locked --bin xspeech

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c
ENV SPEECH_MODELS=/models SPEECH_HOST=0.0.0.0
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates ffmpeg libstdc++6 \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --uid 10001 --create-home speech \
    && install -d -o speech -g speech /models
COPY LICENSE NOTICE /usr/share/doc/xspeech/
COPY --from=build /src/target/release/xspeech /usr/local/bin/xspeech
USER speech
WORKDIR /home/speech
EXPOSE 8766
STOPSIGNAL SIGTERM
CMD ["xspeech"]
