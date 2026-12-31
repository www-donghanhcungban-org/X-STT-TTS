"""Server-to-server subset of the OpenAI audio endpoints."""

import asyncio
import logging
import os
import secrets
import subprocess
import unicodedata
from collections.abc import AsyncIterator, Callable
from contextlib import asynccontextmanager
from typing import Annotated, Literal

from fastapi import FastAPI, File, Form, Request, UploadFile
from fastapi.exceptions import RequestValidationError
from fastapi.responses import JSONResponse, PlainTextResponse, Response
from pydantic import BaseModel, ConfigDict, Field, field_validator
from starlette.concurrency import run_in_threadpool
from starlette.types import ASGIApp, Message, Receive, Scope, Send

from . import audio
from .engine import Engine, Language, Transcript, UpstreamError

MAX_UPLOAD = 10 * 1024 * 1024
STT = "/v1/audio/transcriptions"
TTS = "/v1/audio/speech"
TTS_MODEL: Literal["x-tts"] = "x-tts"
logger = logging.getLogger("xspeech")


class Speech(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True, allow_inf_nan=False)
    model: Literal["x-tts", "tts-1"] = TTS_MODEL
    input: str = Field(min_length=1, max_length=4000)
    voice: str = Field(min_length=1, max_length=80)
    speed: float = Field(default=1.0, ge=0.5, le=2, strict=True)
    response_format: audio.Format = "mp3"

    @field_validator("input")
    @classmethod
    def validate_text(cls, value: str) -> str:
        if not any(c.isalnum() for c in value) or any(
            unicodedata.category(c) in ("Cc", "Cs") and c not in "\t\r\n" for c in value
        ):
            raise ValueError("Invalid speech input")
        return unicodedata.normalize("NFC", value)


def error(status: int, code: str) -> JSONResponse:
    headers = {"Cache-Control": "no-store"}
    if status == 401:
        headers["WWW-Authenticate"] = "Bearer"
    if status == 429:
        headers["Retry-After"] = "2"
    return JSONResponse(
        {"error": {"code": code, "message": code.replace("_", " ")}},
        status_code=status,
        headers=headers,
    )


class Boundary:
    """Authenticate and cap actual bytes (including chunked HTTP) before parsing forms."""

    def __init__(self, app: ASGIApp, key: str) -> None:
        self.app = app
        self.token = f"Bearer {key}".encode("ascii")
        self.busy: set[str] = set()

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] != "http" or scope["path"] in {"/healthz", "/readyz"}:
            await self.app(scope, receive, send)
            return
        headers = dict(scope["headers"])
        if not secrets.compare_digest(headers.get(b"authorization", b""), self.token):
            await error(401, "unauthorized")(scope, receive, send)
            return
        route = scope["path"]
        if route not in {STT, TTS} or scope["method"] != "POST":
            await self.app(scope, receive, send)
            return
        if route in self.busy:
            await error(429, "engine_busy")(scope, receive, send)
            return
        self.busy.add(route)
        try:
            limit = MAX_UPLOAD + 65536 if route == STT else 65536
            body = bytearray()
            try:
                async with asyncio.timeout(20):
                    while True:
                        event = await receive()
                        if event["type"] == "http.disconnect":
                            return
                        part = event.get("body", b"")
                        if len(body) + len(part) > limit:
                            await error(413, "request_too_large")(scope, receive, send)
                            return
                        body.extend(part)
                        if not event.get("more_body", False):
                            break
            except TimeoutError:
                await error(408, "upload_timeout")(scope, receive, send)
                return

            async def replay() -> Message:
                return {"type": "http.request", "body": bytes(body), "more_body": False}

            await self.app(scope, replay, send)
        finally:
            self.busy.remove(route)


def subtitles(result: Transcript, webvtt: bool) -> str:
    def stamp(seconds: float) -> str:
        secs, ms = divmod(round(seconds * 1000), 1000)
        mins, secs = divmod(secs, 60)
        hours, mins = divmod(mins, 60)
        sep = "." if webvtt else ","
        return f"{hours:02}:{mins:02}:{secs:02}{sep}{ms:03}"

    lines = ["WEBVTT\n\n"] if webvtt else []
    for item in result.segments:
        lines.append(f"{item.id + 1}\n{stamp(item.start)} --> {stamp(item.end)}\n{item.text}\n\n")
    return "".join(lines)


def create_app(factory: Callable[[], Engine] = Engine) -> FastAPI:
    key = os.environ.get("SPEECH_API_KEY", "")
    if len(key) < 24 or not key.isascii() or not key.isprintable() or " " in key:
        raise ValueError("SPEECH_API_KEY must contain at least 24 visible ASCII characters")

    @asynccontextmanager
    async def lifespan(app: FastAPI) -> AsyncIterator[None]:
        app.state.engine = await run_in_threadpool(factory)
        yield
        app.state.engine = None

    app = FastAPI(
        title="X-STT-TTS",
        version="0.1.0",
        lifespan=lifespan,
        docs_url=None,
        redoc_url=None,
        redirect_slashes=False,
    )
    app.add_middleware(Boundary, key=key)

    @app.exception_handler(RequestValidationError)
    async def invalid(request: Request, exc: RequestValidationError) -> Response:
        # The standard validation response repeats the caller's input.
        return error(422, "invalid_request")

    @app.exception_handler(audio.TooLong)
    async def too_long(request: Request, exc: audio.TooLong) -> Response:
        return error(413, "audio_too_long")

    @app.exception_handler(audio.InvalidAudio)
    async def bad_audio(request: Request, exc: audio.InvalidAudio) -> Response:
        return error(400, "invalid_audio")

    @app.exception_handler(UpstreamError)
    async def unavailable(request: Request, exc: UpstreamError) -> Response:
        return error(502, "voice_unavailable")

    @app.get("/healthz")
    def health() -> dict[str, str]:
        return {"status": "ok"}

    @app.get("/readyz")
    def ready() -> Response:
        if not getattr(app.state, "engine", None):
            return error(503, "loading")
        return JSONResponse({"status": "ready"})

    @app.get("/v1/models")
    def models() -> dict[str, object]:
        return {
            "object": "list",
            "data": [
                {"id": name, "object": "model", "owned_by": "local"}
                for name in (*app.state.engine.stt_models, TTS_MODEL)
            ],
        }

    @app.get("/v1/audio/voices")
    def voices() -> dict[str, list[str]]:
        return {"voices": app.state.engine.voices}

    @app.post(
        TTS,
        response_class=Response,
        responses={200: {"content": {t: {} for t in audio.MIME.values()}}},
    )
    def speech(body: Speech) -> Response:
        engine: Engine = app.state.engine
        if body.voice not in engine.voices:
            return error(422, "unknown_voice")
        try:
            data = engine.speak(body.input, body.voice, body.response_format, body.speed)
        except (audio.TooLong, UpstreamError):
            raise
        except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as exc:
            logger.error("TTS failure (%s)", type(exc).__name__)
            return error(503, "synthesis_failed")
        return Response(
            data, media_type=audio.MIME[body.response_format], headers={"Cache-Control": "no-store"}
        )

    @app.post(
        STT,
        responses={
            200: {
                "content": {
                    "application/json": {},
                    "text/plain": {},
                    "text/vtt": {},
                    "application/x-subrip": {},
                }
            }
        },
    )
    def transcriptions(
        file: Annotated[UploadFile, File()],
        model: Annotated[
            Literal["whisper-large-v3-turbo", "whisper-1", "zipformer-vi", "whisper-local"] | None,
            Form(),
        ] = None,
        language: Annotated[Language, Form()] = "auto",
        response_format: Annotated[
            Literal["json", "text", "verbose_json", "srt", "vtt"], Form()
        ] = "json",
    ) -> Response:
        data = file.file.read(MAX_UPLOAD + 1)
        if len(data) > MAX_UPLOAD:
            return error(413, "request_too_large")
        engine: Engine = app.state.engine
        has_whisper = any(name.startswith("whisper-") for name in engine.stt_models)
        if model is None:
            model = "whisper-1" if has_whisper else "zipformer-vi"
        if model == "whisper-1" and not has_whisper:
            return error(422, "model_not_enabled")
        if model != "whisper-1" and model not in engine.stt_models:
            return error(422, "model_not_enabled")
        if model == "zipformer-vi" and language == "en":
            return error(422, "unsupported_language")
        try:
            result = engine.transcribe(data, language, model)
        except (audio.TooLong, audio.InvalidAudio):
            raise
        except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as exc:
            logger.error("STT failure (%s)", type(exc).__name__)
            return error(503, "transcription_failed")
        headers = {"Cache-Control": "no-store"}
        if response_format == "text":
            return PlainTextResponse(result.text, headers=headers)
        if response_format in {"srt", "vtt"}:
            vtt = response_format == "vtt"
            return Response(
                subtitles(result, vtt),
                media_type="text/vtt" if vtt else "application/x-subrip",
                headers=headers,
            )
        return JSONResponse(
            result.model_dump() if response_format == "verbose_json" else {"text": result.text},
            headers=headers,
        )

    return app
