"""JSON logs and W3C trace context. Never records request text, audio or credentials."""

import json
import logging
import re
import secrets
import sys
import traceback
from contextvars import ContextVar
from datetime import UTC, datetime
from typing import NamedTuple

FIELDS = ("event", "method", "route", "status", "duration_ms", "client", "error")
TRACEPARENT = re.compile(r"00-([0-9a-f]{32})-([0-9a-f]{16})-([0-9a-f]{2})")
REQUEST_ID = re.compile(r"[A-Za-z0-9._-]{1,64}")


class Trace(NamedTuple):
    request_id: str
    trace_id: str
    flags: str = "01"


current: ContextVar[Trace | None] = ContextVar("trace", default=None)


def begin(request_id: str, traceparent: str) -> Trace:
    """Keep well-formed identifiers from the caller. Replace anything else."""
    parent = TRACEPARENT.fullmatch(traceparent)
    if parent and parent[1] != "0" * 32 and parent[2] != "0" * 16:
        trace_id, flags = parent[1], parent[3]
    else:
        trace_id, flags = secrets.token_hex(16), "01"
    if not REQUEST_ID.fullmatch(request_id):
        request_id = secrets.token_hex(16)
    trace = Trace(request_id, trace_id, flags)
    current.set(trace)
    return trace


def outgoing() -> dict[str, str]:
    """Headers for a call made on behalf of the current request."""
    trace = current.get()
    if trace is None:
        return {}
    return {"traceparent": f"00-{trace.trace_id}-{secrets.token_hex(8)}-{trace.flags}"}


class JsonFormatter(logging.Formatter):
    def format(self, record: logging.LogRecord) -> str:
        entry: dict[str, object] = {
            "time": datetime.fromtimestamp(record.created, UTC).isoformat(timespec="milliseconds"),
            "level": record.levelname,
            "logger": record.name,
            "message": record.getMessage(),
        }
        if trace := current.get():
            entry |= {"request_id": trace.request_id, "trace_id": trace.trace_id}
        entry |= {name: vars(record)[name] for name in FIELDS if name in vars(record)}
        if record.exc_info and record.exc_info[1]:
            entry |= describe(record.exc_info[1])
        # json.dumps escapes line breaks and control characters from callers.
        return json.dumps(entry, ensure_ascii=False)


def describe(error: BaseException) -> dict[str, object]:
    """Type, stack and causes. Messages stay out: native libraries quote the input text."""
    causes: list[str] = []
    frames: list[str] = []
    item: BaseException | None = error
    while item is not None and len(causes) < 8:
        causes.append(type(item).__qualname__)
        frames.extend(
            f"{frame.filename}:{frame.lineno} {frame.name}"
            for frame in traceback.extract_tb(item.__traceback__)
        )
        item = item.__cause__ or (None if item.__suppress_context__ else item.__context__)
    return {
        "exception.type": causes[0],
        "exception.causes": causes[1:],
        "exception.stacktrace": frames,
    }


def configure() -> None:
    handler = logging.StreamHandler(sys.stderr)
    handler.setFormatter(JsonFormatter())
    root = logging.getLogger()
    root.handlers = [handler]
    root.setLevel(logging.INFO)
    # httpx logs full URLs at INFO.
    logging.getLogger("httpx").setLevel(logging.WARNING)
