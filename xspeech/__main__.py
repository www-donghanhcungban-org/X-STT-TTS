"""Validate the environment, then serve until SIGTERM and drain running requests."""

import logging
import signal
import sys
from types import FrameType

import uvicorn
from pydantic import ValidationError

from . import telemetry
from .api import create_app
from .config import Settings


def stop(signum: int, frame: FrameType | None) -> None:
    # Uvicorn drains first, then raises the signal again for the outer handler.
    sys.exit(0)


def main() -> None:
    telemetry.configure()
    logger = logging.getLogger("xspeech")
    try:
        settings = Settings.load()
        app = create_app(settings=settings)
    except ValidationError as exc:
        for problem in exc.errors(include_input=False, include_url=False, include_context=False):
            name = ".".join(str(part) for part in problem["loc"])
            print(f"Invalid configuration: {name} {problem['msg']}".strip(), file=sys.stderr)
        sys.exit(2)
    except ValueError as exc:
        print(f"Invalid configuration: {exc}", file=sys.stderr)
        sys.exit(2)
    logger.info("starting profile=%s threads=%d", settings.profile, settings.threads)
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    uvicorn.run(
        app,
        host=settings.host,
        port=settings.port,
        access_log=False,
        log_config=None,
        server_header=False,
        timeout_graceful_shutdown=settings.drain_seconds,
    )


if __name__ == "__main__":
    main()
