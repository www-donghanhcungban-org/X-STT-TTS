FROM python:3.13-slim-bookworm
ENV PYTHONUNBUFFERED=1 PYTHONDONTWRITEBYTECODE=1 PATH="/app/.venv/bin:$PATH" SPEECH_MODELS=/models
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ffmpeg libgomp1 ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --uid 10001 --create-home speech \
    && install -d -o speech -g speech /models
RUN pip install --no-cache-dir uv==0.13.9
COPY pyproject.toml uv.lock ./
COPY --chown=speech:speech xspeech ./xspeech
RUN uv sync --locked --no-dev --no-cache --no-editable && uv pip check
USER speech
WORKDIR /home/speech
EXPOSE 8766
CMD ["uvicorn", "xspeech.api:create_app", "--factory", "--host", "0.0.0.0", "--port", "8766", "--no-access-log"]
