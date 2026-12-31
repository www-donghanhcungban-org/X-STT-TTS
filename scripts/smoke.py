"""Run against real local weights. Never sends an audio file to a third party."""

import json
import os
import subprocess
import time
import unicodedata
from pathlib import Path

import httpx

from xspeech import audio
from xspeech.api import STT, TTS


def tokens(text: str) -> list[str]:
    return "".join(
        c if c.isalnum() else " " for c in unicodedata.normalize("NFC", text).lower()
    ).split()


def edits(words: list[str], hypothesis: list[str]) -> int:
    row = list(range(len(hypothesis) + 1))
    for i, word in enumerate(words, 1):
        current = [i]
        for j, item in enumerate(hypothesis, 1):
            current.append(min(row[j] + 1, current[-1] + 1, row[j - 1] + (word != item)))
        row = current
    return row[-1]


def main() -> None:
    root = os.getenv("SPEECH_URL", "http://127.0.0.1:8766")
    headers = {"Authorization": "Bearer " + os.environ["SPEECH_API_KEY"]}
    with httpx.Client(base_url=root, headers=headers, timeout=300, trust_env=False) as client:
        client.get("/readyz").raise_for_status()
        catalog = client.get("/v1/models").raise_for_status().json()["data"]
        names = {entry["id"] for entry in catalog}
        vi_only = names == {"zipformer-vi", "x-tts"}
        compact = "tinyasr" in names
        # Without a name, compact picks the model for the language.
        default_en = None if compact else "whisper-1"
        default_vi = "zipformer-vi" if vi_only else default_en
        for lang, voice, sentence in [
            (
                "vi",
                os.getenv("SMOKE_VI_VOICE", "dl-bich-tinh" if compact else "vi-vais"),
                "Xin chào các bạn. Hôm nay chúng ta cùng học tiếng Việt.",
            ),
            (
                "en",
                "dl-nora-grant" if compact else "af_heart",
                "Welcome to our first English lesson. Let us practice speaking together.",
            ),
        ]:
            if vi_only and lang == "en":
                continue
            before = time.monotonic()
            speech = client.post(
                TTS,
                json={
                    "model": "x-tts",
                    "voice": voice,
                    "input": sentence,
                    "response_format": "mp3",
                },
            )
            speech.raise_for_status()
            elapsed = time.monotonic() - before
            if speech.headers["content-type"] != "audio/mpeg" or not len(
                audio.decode(speech.content)
            ):
                raise RuntimeError("Invalid TTS audio")
            if target := os.getenv("SMOKE_OUTPUT"):
                Path(target).mkdir(parents=True, exist_ok=True)
                (Path(target) / f"{lang}.mp3").write_bytes(speech.content)
            webm = subprocess.run(
                [
                    "ffmpeg",
                    "-loglevel",
                    "error",
                    "-i",
                    "pipe:0",
                    "-c:a",
                    "libopus",
                    "-f",
                    "webm",
                    "pipe:1",
                ],
                input=speech.content,
                capture_output=True,
                timeout=30,
                check=True,
            ).stdout
            model = os.getenv("SMOKE_VI_MODEL", default_vi or "") if lang == "vi" else default_en
            before = time.monotonic()
            stt = client.post(
                STT,
                files={"file": ("sample.webm", webm, "audio/webm")},
                data={
                    **({"model": model} if model else {}),
                    "language": lang,
                    "response_format": "verbose_json",
                },
            )
            stt.raise_for_status()
            seconds = time.monotonic() - before
            result = stt.json()
            expected = tokens(sentence)
            actual = tokens(result["text"])
            duration = result["duration"]
            print(
                json.dumps(
                    {
                        "voice": voice,
                        "expected": sentence,
                        "heard": result["text"],
                        "edits": edits(expected, actual),
                        "tokens": len(expected),
                        "audio_s": round(duration, 3),
                        "tts_s": round(elapsed, 3),
                        "stt_s": round(seconds, 3),
                        "tts_rtf": round(elapsed / duration, 3),
                        "stt_rtf": round(seconds / duration, 3),
                    },
                    ensure_ascii=False,
                ),
                flush=True,
            )
            if not result["segments"] or not set(expected).intersection(actual):
                raise RuntimeError("No matching speech in round trip")


if __name__ == "__main__":
    main()
