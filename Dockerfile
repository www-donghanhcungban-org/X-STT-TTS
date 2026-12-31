FROM rust:1-slim-bookworm@sha256:caa025454039d15b7ee1b7b546feda744fd691614fb9a9299c92b33459e0d7de AS tinyasr
RUN apt-get update && apt-get install -y --no-install-recommends git ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY scripts/build-tinyasr.sh /build-tinyasr.sh
RUN bash /build-tinyasr.sh /out

FROM python:3.13-slim-bookworm@sha256:e7eb637a371cde6969075753238611dfda78dc9eeea4b5790708ebf4f1addee7
ENV PYTHONUNBUFFERED=1 PYTHONDONTWRITEBYTECODE=1 PATH="/app/.venv/bin:$PATH" SPEECH_MODELS=/models \
    SPEECH_HOST=0.0.0.0 SPEECH_TINYASR_LIB=/opt/tinyasr/libtinyasr.so
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ffmpeg libgomp1 ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --uid 10001 --create-home speech \
    && install -d -o speech -g speech /models
RUN pip install --no-cache-dir uv==0.13.9
COPY pyproject.toml uv.lock LICENSE NOTICE ./
COPY --chown=speech:speech xspeech ./xspeech
RUN uv sync --locked --no-dev --no-cache --no-editable --extra compact && uv pip check
COPY --from=tinyasr /out/libtinyasr.so /opt/tinyasr/libtinyasr.so
USER speech
WORKDIR /home/speech
EXPOSE 8766
STOPSIGNAL SIGTERM
CMD ["python", "-m", "xspeech"]
