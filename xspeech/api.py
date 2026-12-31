"""Server-to-server subset of the OpenAI audio endpoints."""

import asyncio
import logging
import secrets
import subprocess
import time
import unicodedata
from collections.abc import AsyncIterator, Callable
from contextlib import AbstractAsyncContextManager, asynccontextmanager, nullcontext
from typing import Annotated, Any, Literal

from fastapi import FastAPI, File, Form, Request, Security, UploadFile
from fastapi.exceptions import RequestValidationError
from fastapi.responses import JSONResponse, PlainTextResponse, Response
from fastapi.security import HTTPBearer
from pydantic import BaseModel, ConfigDict, Field, field_validator
from starlette.concurrency import run_in_threadpool
from starlette.exceptions import HTTPException
from starlette.types import ASGIApp, Message, Receive, Scope, Send

from . import audio, telemetry
from .config import Settings
from .engine import Engine, Language, Transcript, UpstreamError

MAX_UPLOAD = 10 * 1024 * 1024
STT = "/v1/audio/transcriptions"
TTS = "/v1/audio/speech"
TTS_MODEL: Literal["x-tts"] = "x-tts"
HEALTH = {"/healthz", "/readyz"}
PROBLEM = "application/problem+json"
TITLES = {
    400: "Bad request",
    401: "Unauthorized",
    404: "Not found",
    405: "Method not allowed",
    408: "Request timeout",
    413: "Content too large",
    422: "Unprocessable content",
    429: "Too many requests",
    500: "Internal server error",
    502: "Bad gateway",
    503: "Service unavailable",
}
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


class ErrorCode(BaseModel):
    code: str
    message: str


class Problem(BaseModel):
    """RFC 9457 details. `error` repeats the code in the shape OpenAI clients read."""

    type: str
    title: str
    status: int
    detail: str
    request_id: str
    trace_id: str
    error: ErrorCode


def error(status: int, code: str, retry_after: int = 2) -> JSONResponse:
    headers = {"Cache-Control": "no-store"}
    if status == 401:
        headers["WWW-Authenticate"] = "Bearer"
    if status == 429:
        headers["Retry-After"] = str(retry_after)
    trace = telemetry.current.get() or telemetry.begin("", "")
    message = code.replace("_", " ")
    problem = Problem(
        type=f"urn:xspeech:error:{code}",
        title=TITLES.get(status, "Error"),
        status=status,
        detail=message,
        request_id=trace.request_id,
        trace_id=trace.trace_id,
        error=ErrorCode(code=code, message=message),
    )
    return JSONResponse(
        problem.model_dump(), status_code=status, headers=headers, media_type=PROBLEM
    )


def problems(*codes: int) -> dict[int | str, dict[str, Any]]:
    schema = {"$ref": "#/components/schemas/Problem"}
    return {
        code: {"description": TITLES[code], "content": {PROBLEM: {"schema": schema}}}
        for code in codes
    }


def document(app: FastAPI) -> Callable[[], dict[str, Any]]:
    """FastAPI registers response models for plain JSON only. Add the problem schema."""
    generate = app.openapi

    def openapi() -> dict[str, Any]:
        schemas = generate().setdefault("components", {}).setdefault("schemas", {})
        if "Problem" not in schemas:
            problem = Problem.model_json_schema(ref_template="#/components/schemas/{model}")
            schemas |= problem.pop("$defs")
            schemas["Problem"] = problem
        return generate()

    return openapi


class Quota:
    """Fixed one-minute window per client address, counted before the key is checked."""

    def __init__(self, limit: int, clock: Callable[[], float] = time.monotonic) -> None:
        self.limit, self.clock = limit, clock
        self.started = clock()
        self.used: dict[str, int] = {}

    def wait(self, client: str) -> int:
        """Seconds until the next request may pass. Zero admits this one."""
        elapsed = self.clock() - self.started
        if elapsed >= 60:
            self.started, elapsed = self.clock(), 0.0
            self.used.clear()
        count = self.used.get(client, 0)
        if count >= self.limit:
            return max(1, round(60 - elapsed))
        self.used[client] = count + 1
        return 0


class Slot:
    """A few running calls (one by default), plus a short first-come queue in front of them."""

    def __init__(self, depth: int, seconds: float, width: int = 1) -> None:
        self.depth, self.seconds = depth, seconds
        self.lock = asyncio.Semaphore(width)
        self.waiting = 0

    async def acquire(self) -> bool:
        if self.lock.locked() and self.waiting >= self.depth:
            return False
        self.waiting += 1
        try:
            async with asyncio.timeout(self.seconds):
                return await self.lock.acquire()
        except TimeoutError:
            return False
        finally:
            self.waiting -= 1


class Busy(Exception):
    """The model's queue is full or the wait took too long."""


# Fixed texts, so that no request value ever reaches a log message.
STT_FAILED = {
    "tinyasr": "STT failure in tinyasr",
    "zipformer-vi": "STT failure in zipformer-vi",
    "whisper-1": "STT failure in whisper",
    "whisper-local": "STT failure in whisper",
    "whisper-large-v3-turbo": "STT failure in whisper",
}
FAILURES = (RuntimeError, ValueError, OSError, subprocess.SubprocessError)


class Lanes:
    """One queue per STT model, so a slow Whisper call never holds up TinyASR."""

    def __init__(self, depth: int, seconds: float) -> None:
        self.slots = {name: Slot(depth, seconds) for name in ("tinyasr", "whisper-1")}
        # The request body is read before its language is known. Admit enough to fill both queues.
        self.entrance = Slot(0, seconds, len(self.slots) * (1 + depth))

    @asynccontextmanager
    async def use(self, name: str) -> AsyncIterator[None]:
        slot = self.slots["tinyasr" if name == "tinyasr" else "whisper-1"]
        if not await slot.acquire():
            raise Busy
        try:
            yield
        finally:
            slot.lock.release()


class Boundary:
    """Authenticate and cap actual bytes (including chunked HTTP) before parsing forms."""

    def __init__(self, app: ASGIApp, key: str, quota: Quota, slots: dict[str, Slot]) -> None:
        self.app = app
        self.quota = quota
        self.token = f"Bearer {key}".encode("ascii")
        self.slots = slots

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] != "http":
            await self.app(scope, receive, send)
            return
        headers = dict(scope["headers"])
        trace = telemetry.begin(
            headers.get(b"x-request-id", b"").decode("latin-1"),
            headers.get(b"traceparent", b"").decode("latin-1"),
        )
        started = time.monotonic()
        status = 0

        async def tagged(message: Message) -> None:
            nonlocal status
            if message["type"] == "http.response.start":
                status = message["status"]
                extra = (b"x-request-id", trace.request_id.encode("ascii"))
                message = {**message, "headers": [*message.get("headers", []), extra]}
            await send(message)

        try:
            await self.guard(scope, headers, receive, tagged)
        except Exception:
            logger.exception("unhandled error")
            if status:
                raise
            await error(500, "internal_error")(scope, receive, tagged)
        finally:
            if scope["path"] not in HEALTH:
                failed = logging.ERROR if status >= 500 else logging.WARNING
                logger.log(
                    failed if status >= 400 else logging.INFO,
                    "request",
                    extra={
                        "event": "http.request",
                        "method": scope["method"],
                        "route": scope["path"][:200],
                        "status": status,
                        "duration_ms": round((time.monotonic() - started) * 1000),
                    },
                )

    async def guard(
        self, scope: Scope, headers: dict[bytes, bytes], receive: Receive, send: Send
    ) -> None:
        if scope["path"] in HEALTH:
            await self.app(scope, receive, send)
            return
        client = scope.get("client")
        if wait := self.quota.wait(client[0] if client else ""):
            await error(429, "rate_limited", wait)(scope, receive, send)
            return
        if not secrets.compare_digest(headers.get(b"authorization", b""), self.token):
            await error(401, "unauthorized")(scope, receive, send)
            return
        route = scope["path"]
        if route not in {STT, TTS} or scope["method"] != "POST":
            await self.app(scope, receive, send)
            return
        slot = self.slots[route]
        if not await slot.acquire():
            await error(429, "engine_busy")(scope, receive, send)
            return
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
            slot.lock.release()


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


def create_app(
    factory: Callable[[], Engine] | None = None, settings: Settings | None = None
) -> FastAPI:
    settings = settings or Settings.load()
    if settings.api_key is None:
        raise ValueError("SPEECH_API_KEY is required")
    build = factory or (lambda: Engine(settings))

    @asynccontextmanager
    async def lifespan(app: FastAPI) -> AsyncIterator[None]:
        app.state.engine = await run_in_threadpool(build)
        yield
        app.state.engine = None

    app = FastAPI(
        title="X-STT-TTS",
        version="0.1.0",
        lifespan=lifespan,
        docs_url=None,
        redoc_url=None,
        redirect_slashes=False,
        responses=problems(422),
    )
    slots = {route: Slot(settings.queue, settings.queue_seconds) for route in (STT, TTS)}
    lanes = None
    if settings.whisper_for_english:
        lanes = Lanes(settings.queue, settings.queue_seconds)
        slots[STT] = lanes.entrance

    def lane(name: str) -> AbstractAsyncContextManager[None]:
        # With one model, Boundary already admits a single request.
        return lanes.use(name) if lanes else nullcontext()

    app.add_middleware(
        Boundary,
        key=settings.api_key.get_secret_value(),
        quota=Quota(settings.rate_per_minute),
        slots=slots,
    )
    # Documents the scheme. Boundary has already rejected a missing or wrong key.
    secured = [Security(HTTPBearer(auto_error=False))]

    @app.exception_handler(RequestValidationError)
    async def invalid(request: Request, exc: RequestValidationError) -> Response:
        # The standard validation response repeats the caller's input.
        return error(422, "invalid_request")

    @app.exception_handler(HTTPException)
    async def framework(request: Request, exc: HTTPException) -> Response:
        codes = {404: "not_found", 405: "method_not_allowed"}
        response = error(exc.status_code, codes.get(exc.status_code, "invalid_request"))
        response.headers.update(exc.headers or {})
        return response

    @app.exception_handler(audio.TooLong)
    async def too_long(request: Request, exc: audio.TooLong) -> Response:
        return error(413, "audio_too_long")

    @app.exception_handler(audio.InvalidAudio)
    async def bad_audio(request: Request, exc: audio.InvalidAudio) -> Response:
        return error(400, "invalid_audio")

    @app.exception_handler(Busy)
    async def busy(request: Request, exc: Busy) -> Response:
        return error(429, "engine_busy")

    @app.exception_handler(UpstreamError)
    async def unavailable(request: Request, exc: UpstreamError) -> Response:
        return error(502, "voice_unavailable")

    @app.get("/healthz", responses={200: {"description": "Process is running"}})
    def health() -> dict[str, str]:
        return {"status": "ok"}

    @app.get("/readyz", responses=problems(503))
    def ready() -> Response:
        if not getattr(app.state, "engine", None):
            return error(503, "loading")
        return JSONResponse({"status": "ready"})

    @app.get("/v1/models", dependencies=secured, responses=problems(401, 429))
    def models() -> dict[str, object]:
        return {
            "object": "list",
            "data": [
                {"id": name, "object": "model", "owned_by": "local"}
                for name in (*app.state.engine.stt_models, TTS_MODEL)
            ],
        }

    @app.get("/v1/audio/voices", dependencies=secured, responses=problems(401, 429))
    def voices() -> dict[str, list[str]]:
        return {"voices": app.state.engine.voices}

    @app.post(
        TTS,
        dependencies=secured,
        response_class=Response,
        responses={
            200: {"content": {t: {} for t in audio.MIME.values()}},
            **problems(400, 401, 408, 413, 429, 502, 503),
        },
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
            logger.error("TTS failure", exc_info=exc)
            return error(503, "synthesis_failed")
        return Response(
            data, media_type=audio.MIME[body.response_format], headers={"Cache-Control": "no-store"}
        )

    @app.post(
        STT,
        dependencies=secured,
        responses={
            **problems(400, 401, 408, 413, 429, 503),
            200: {
                "content": {
                    "application/json": {},
                    "text/plain": {},
                    "text/vtt": {},
                    "application/x-subrip": {},
                }
            },
        },
    )
    async def transcriptions(
        file: Annotated[UploadFile, File()],
        model: Annotated[
            Literal[
                "whisper-large-v3-turbo", "whisper-1", "zipformer-vi", "whisper-local", "tinyasr"
            ]
            | None,
            Form(),
        ] = None,
        language: Annotated[Language, Form()] = "auto",
        response_format: Annotated[
            Literal["json", "text", "verbose_json", "srt", "vtt"], Form()
        ] = "json",
    ) -> Response:
        data = await file.read(MAX_UPLOAD + 1)
        if len(data) > MAX_UPLOAD:
            return error(413, "request_too_large")
        engine: Engine = app.state.engine
        has_whisper = any(name.startswith("whisper-") for name in engine.stt_models)
        name: str = model or ("whisper-1" if has_whisper else engine.stt_models[0])
        if name == "whisper-1" and not has_whisper:
            return error(422, "model_not_enabled")
        if name != "whisper-1" and name not in engine.stt_models:
            return error(422, "model_not_enabled")
        if name == "zipformer-vi" and language == "en":
            return error(422, "unsupported_language")
        order = [name]
        if model is None and has_whisper and "tinyasr" in engine.stt_models:
            # Both models are loaded and the caller named none: the language decides,
            # and the other model takes over when the first one fails or stays busy.
            order = ["whisper-1", "tinyasr"]
            if language == "auto":
                try:
                    async with lane("tinyasr"):
                        language = await run_in_threadpool(engine.identify, data)
                except (Busy, *FAILURES) as exc:
                    logger.warning("Language detection failure", exc_info=exc)
            if language == "vi":
                order.reverse()
        for position, name in enumerate(order, 1):
            try:
                async with lane(name):
                    result = await run_in_threadpool(engine.transcribe, data, language, name)
                break
            except (audio.TooLong, audio.InvalidAudio):
                raise
            except (Busy, *FAILURES) as exc:
                logger.error(STT_FAILED[name], exc_info=exc)
                if position == len(order):
                    if isinstance(exc, Busy):
                        raise
                    return error(503, "transcription_failed")
        headers = {"Cache-Control": "no-store", "X-Speech-Model": name}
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

    app.openapi = document(app)  # type: ignore[method-assign]
    return app
