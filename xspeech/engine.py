"""CPU speech pipeline. The API serializes access to the native model instances."""

import importlib
import os
import re
import textwrap
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any, Literal
from urllib.parse import urlsplit

import httpx
import numpy as np
import sherpa_onnx as sherpa
from pydantic import BaseModel

from . import audio, models

Language = Literal["vi", "en", "auto"]
KOKORO = {"af_heart": 3, "am_michael": 16, "bf_emma": 21, "bm_george": 26}
VIENEU = {"vi-haidang": "Hải Đăng", "vi-maianh": "Mai Anh"}
VAIS = "vi-vais"
WINDOW = 512


class Segment(BaseModel):
    id: int
    start: float
    end: float
    text: str


class Transcript(BaseModel):
    text: str
    language: str
    duration: float
    segments: list[Segment]


def chunks(text: str) -> Iterator[str]:
    """Respect sentence boundaries and bound the native model's input length."""
    for sentence in re.split(r"(?<=[.!?…])\s+|\n+", text):
        yield from textwrap.wrap(sentence.strip(), width=200, break_on_hyphens=False)


def path(root: Path, filename: str) -> str:
    item = root / filename
    if not item.exists():
        raise RuntimeError(f"Missing {filename}. Run python -m xspeech.models")
    return str(item)


def local_tts(root: Path, threads: int, vi_only: bool) -> tuple[Any, Any]:
    vi, en = root / models.VI, root / models.EN
    vits = sherpa.OfflineTtsVitsModelConfig(
        model=path(vi, "vi_VN-vais1000_low.onnx"),
        tokens=path(vi, "tokens.txt"),
        data_dir=path(vi, "espeak-ng-data"),
    )
    vietnamese = sherpa.OfflineTtsConfig(
        model=sherpa.OfflineTtsModelConfig(vits=vits, num_threads=threads),
        rule_fsts=path(root / models.TN, "vietnamese_tn.fst"),
    )
    if not vietnamese.validate():
        raise RuntimeError("Invalid Vietnamese TTS configuration")
    if vi_only:
        return sherpa.OfflineTts(vietnamese), None
    kokoro = sherpa.OfflineTtsKokoroModelConfig(
        model=path(en, "model.int8.onnx"),
        voices=path(en, "voices.bin"),
        tokens=path(en, "tokens.txt"),
        data_dir=path(en, "espeak-ng-data"),
        lexicon=path(en, "lexicon-us-en.txt"),
    )
    english = sherpa.OfflineTtsConfig(
        model=sherpa.OfflineTtsModelConfig(kokoro=kokoro, num_threads=threads)
    )
    if not english.validate():
        raise RuntimeError("Invalid TTS configuration")
    return sherpa.OfflineTts(vietnamese), sherpa.OfflineTts(english)


def synthesize_local(engine: Any, sid: int, text: str, speed: float) -> tuple[bytes, int]:
    pcm = bytearray()
    rate = int(engine.sample_rate)
    for part in chunks(text):
        if not any(ch.isalnum() for ch in part):
            continue
        samples = np.asarray(engine.generate(part, sid=sid, speed=speed).samples, dtype=np.float32)
        if not samples.size or not np.all(np.isfinite(samples)):
            raise RuntimeError("Empty or invalid synthesis")
        if pcm:
            pcm.extend(bytes(round(rate * 0.12) * 2))
        pcm.extend((samples.clip(-1, 1) * 32767).astype("<i2").tobytes())
        if len(pcm) > 2 * rate * audio.MAX_SPEECH_SECONDS:
            raise audio.TooLong
    return bytes(pcm), rate


class UpstreamError(Exception):
    pass


class VieNeu:
    """Explicitly configured self-hosted v3 Turbo server, preset voices only."""

    def __init__(self, url: str, key: str):
        parsed = urlsplit(url)
        if (
            parsed.scheme not in {"http", "https"}
            or not parsed.hostname
            or parsed.username
            or parsed.password
            or parsed.query
            or parsed.fragment
            or not key
        ):
            raise ValueError("VIENEU_URL and VIENEU_API_KEY required for VieNeu")
        self.url = url.rstrip("/") + "/v1/audio/speech"
        self.key = key

    def generate(self, text: str, voice: str) -> bytes:
        payload = {
            "model": "vieneu-v3-turbo",
            "voice": VIENEU[voice],
            "input": text,
            "response_format": "pcm",
            "sample_rate": 48000,
        }
        pcm = bytearray()
        start = time.monotonic()
        try:
            with httpx.stream(
                "POST",
                self.url,
                json=payload,
                headers={"Authorization": f"Bearer {self.key}"},
                timeout=60,
                trust_env=False,
            ) as response:
                if (
                    response.status_code != 200
                    or response.headers.get("content-type", "").split(";")[0] != "audio/pcm"
                ):
                    raise UpstreamError
                for block in response.iter_bytes(65536):
                    if (
                        time.monotonic() - start > 120
                        or len(pcm) + len(block) > 96000 * audio.MAX_SPEECH_SECONDS
                    ):
                        raise UpstreamError
                    pcm.extend(block)
        except httpx.HTTPError as exc:
            raise UpstreamError from exc
        if not pcm or len(pcm) % 2:
            raise UpstreamError
        return bytes(pcm)


def speech_regions(vad: Any, samples: audio.SampleArray) -> Iterator[tuple[int, int]]:
    """Return disjoint sample offsets. Pad the edges without repeating words."""
    vad.reset()
    last = 0
    for i in range(0, len(samples), WINDOW):
        frame = samples[i : i + WINDOW]
        if len(frame) < WINDOW:
            frame = np.pad(frame, (0, WINDOW - len(frame)))
        vad.accept_waveform(frame)
        if i + WINDOW >= len(samples):
            vad.flush()
        while not vad.empty():
            region = vad.front
            start = max(last, region.start - audio.RATE // 10)
            last = min(len(samples), region.start + len(region.samples) + audio.RATE // 10)
            vad.pop()
            if last > start:
                yield start, last


def accelerated_whisper(root: Path, device: str, threads: int) -> Any:
    """Accept a complete local CT2 directory only. No Hub fallback for the tokenizer."""
    if device not in {"cpu", "cuda"}:
        raise ValueError("SPEECH_DEVICE must be cpu or cuda")
    for name in ("model.bin", "config.json", "tokenizer.json", "preprocessor_config.json"):
        if not (root / name).is_file():
            raise ValueError(f"Missing local CTranslate2 file: {name}")
    whisper = importlib.import_module("faster_whisper")
    return whisper.WhisperModel(
        str(root),
        device=device,
        cpu_threads=threads,
        compute_type="float16" if device == "cuda" else "int8",
        local_files_only=True,
    )


def zipformer(root: Path, threads: int) -> Any:
    return sherpa.OfflineRecognizer.from_transducer(
        encoder=path(root, "encoder.int8.onnx"),
        decoder=path(root, "decoder.onnx"),
        joiner=path(root, "joiner.int8.onnx"),
        tokens=path(root, "tokens.txt"),
        num_threads=threads,
    )


class Engine:
    def __init__(self) -> None:
        root = models.directory()
        threads = int(os.getenv("SPEECH_THREADS", "2"))
        if not 1 <= threads <= 32:
            raise ValueError("SPEECH_THREADS must be in 1..32")
        url = os.getenv("VIENEU_URL")
        self.remote = VieNeu(url, os.getenv("VIENEU_API_KEY", "")) if url else None
        vi_only = models.vietnamese_only()
        self.voices = [VAIS, *([] if vi_only else KOKORO), *(VIENEU if self.remote else {})]
        self.zip = (
            zipformer(root / models.ZIP, threads) if os.getenv("SPEECH_ZIPFORMER") == "1" else None
        )
        device = os.getenv("SPEECH_DEVICE", "cpu")
        ct2 = os.getenv("SPEECH_CT2_DIR")
        self.stt_models: list[str] = []
        if not vi_only:
            self.stt_models.append("whisper-local" if ct2 else "whisper-large-v3-turbo")
        if self.zip:
            self.stt_models.append("zipformer-vi")
        self.ct2 = accelerated_whisper(Path(ct2), device, threads) if ct2 else None
        self.whisper: Any = None
        if not ct2 and not vi_only:
            if device != "cpu":
                raise ValueError("GPU requires SPEECH_CT2_DIR and the accelerated extra")
            files = root / models.WHISPER
            self.whisper = sherpa.OfflineRecognizer.from_whisper(
                encoder=path(files, "turbo-encoder.int8.onnx"),
                decoder=path(files, "turbo-decoder.int8.onnx"),
                tokens=path(files, "turbo-tokens.txt"),
                language="",
                num_threads=threads,
            )
        config = sherpa.VadModelConfig(
            silero_vad=sherpa.SileroVadModelConfig(
                model=path(root, models.VAD),
                min_speech_duration=0.12,
                min_silence_duration=0.5,
                max_speech_duration=22,
                window_size=WINDOW,
            )
        )
        self.vad = sherpa.VoiceActivityDetector(config, buffer_size_in_seconds=30)
        self.vi, self.en = local_tts(root, threads, vi_only)

    def speak(self, text: str, voice: str, fmt: audio.Format, speed: float) -> bytes:
        if voice in VIENEU and self.remote:
            return audio.encode(self.remote.generate(text, voice), 48000, fmt, speed)
        tts = self.vi if voice == VAIS else self.en
        if tts is None:
            raise ValueError("Voice disabled")
        pcm, rate = synthesize_local(tts, KOKORO.get(voice, 0), text, speed)
        return audio.encode(pcm, rate, fmt)

    def transcribe(self, data: bytes, language: Language, model: str = "whisper-1") -> Transcript:
        samples = audio.decode(data)
        segments: list[Segment] = []
        detected = set()
        use_zip = model == "zipformer-vi"
        if use_zip:
            language = "vi"
        elif self.ct2 is None:
            if self.whisper is None:
                raise ValueError("Whisper disabled")
            # Sherpa 1.13 reads language from the recognizer. The HTTP boundary
            # admits one STT request at a time. Always reset after a forced language.
            config = self.whisper.config
            config.model_config.whisper.language = "" if language == "auto" else language
            self.whisper.recognizer.set_config(config)
        for start, end in speech_regions(self.vad, samples):
            region = samples[start:end]
            if self.ct2 is not None and not use_zip:
                parts, info = self.ct2.transcribe(
                    region,
                    language=None if language == "auto" else language,
                    beam_size=5,
                    condition_on_previous_text=False,
                )
                text = "".join(part.text for part in parts).strip()
                lang_code = info.language
            else:
                recognizer = self.zip if use_zip else self.whisper
                if recognizer is None:
                    raise RuntimeError("Zipformer is disabled")
                stream = recognizer.create_stream()
                # Preserve the last syllable when the recording ends mid-frame.
                if not use_zip:
                    region = np.pad(region, (0, audio.RATE // 2))
                stream.accept_waveform(audio.RATE, region)
                recognizer.decode_stream(stream)
                result = stream.result
                text = result.text.strip()
                lang_code = "vi" if use_zip else result.lang.strip("<|>")
            if not text:
                continue
            if lang_code:
                detected.add(lang_code)
            segments.append(
                Segment(id=len(segments), start=start / audio.RATE, end=end / audio.RATE, text=text)
            )
        lang = language if language != "auto" or not detected else ",".join(sorted(detected))
        return Transcript(
            text=" ".join(s.text for s in segments),
            language=lang,
            duration=len(samples) / audio.RATE,
            segments=segments,
        )
