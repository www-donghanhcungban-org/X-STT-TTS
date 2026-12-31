"""Bounded local audio conversion. Only pipe inputs, never a URL or filename."""

import subprocess
from typing import Literal

import numpy as np
from numpy.typing import NDArray

RATE = 16000
MAX_SECONDS = 300
MAX_SPEECH_SECONDS = 600
SampleArray = NDArray[np.float32]
Format = Literal["mp3", "wav", "pcm"]
MIME = {"mp3": "audio/mpeg", "wav": "audio/wav", "pcm": "application/octet-stream"}


class InvalidAudio(ValueError):
    pass


class TooLong(ValueError):
    pass


def convert(data: bytes, *args: str) -> bytes:
    command = [
        "ffmpeg",
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-protocol_whitelist",
        "pipe",
        "-threads",
        "1",
        *args,
        "pipe:1",
    ]
    result = subprocess.run(
        command,
        input=data,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        timeout=30,
        check=True,
    )
    return result.stdout


def decode(data: bytes) -> SampleArray:
    try:
        raw = convert(
            data,
            "-xerror",
            "-format_whitelist",
            "wav,mp3,ogg,flac,matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,aac",
            "-i",
            "pipe:0",
            "-map",
            "0:a:0",
            "-t",
            str(MAX_SECONDS + 1),
            "-ar",
            str(RATE),
            "-ac",
            "1",
            "-f",
            "s16le",
        )
    except subprocess.SubprocessError as exc:
        raise InvalidAudio from exc
    if not raw:
        raise InvalidAudio
    if len(raw) > RATE * 2 * MAX_SECONDS:
        raise TooLong
    return np.frombuffer(raw, dtype="<i2").astype(np.float32) / 32768


def encode(pcm: bytes, rate: int, fmt: Format, speed: float = 1) -> bytes:
    """Produce standard WAV sizes, raw 24 kHz PCM or MP3 for the media worker."""
    if not pcm or len(pcm) % 2:
        raise ValueError("Bad synthesized PCM")
    if len(pcm) > 2 * rate * MAX_SPEECH_SECONDS:
        raise TooLong
    source = ("-f", "s16le", "-ar", str(rate), "-ac", "1", "-i", "pipe:0")
    filters = ("-af", f"atempo={speed}") if speed != 1 else ()
    if fmt == "mp3":
        return convert(pcm, *source, *filters, "-c:a", "libmp3lame", "-b:a", "128k", "-f", "mp3")
    if fmt == "pcm":
        return convert(pcm, *source, *filters, "-ar", "24000", "-f", "s16le")
    if filters:
        pcm = convert(pcm, *source, *filters, "-f", "s16le")
    import io
    import wave

    out = io.BytesIO()
    with wave.open(out, "wb") as wav:
        wav.setparams((1, 2, rate, 0, "NONE", ""))
        wav.writeframes(pcm)
    return out.getvalue()
