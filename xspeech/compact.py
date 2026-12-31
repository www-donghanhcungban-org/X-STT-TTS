"""Small Vietnamese and English pair: TinyASR over its C API, DongLao-TTS over its Rust wheel."""

import ctypes as c
import gzip
import importlib
import json
from collections.abc import Iterator
from pathlib import Path
from typing import Any, NamedTuple

import numpy as np

from . import audio, models

VOICE_PREFIX = "dl-"
# TinyASR checks the model files it is given against this library version.
ABI = 10
FLOATS = c.POINTER(c.c_float)
PAUSE = 0.7
MAX_CUE_SECONDS = 7.0
MAX_CUE_CHARS = 84


class Word(NamedTuple):
    text: str
    start: float
    end: float


def cues(words: list[Word], duration: float) -> Iterator[tuple[float, float, str]]:
    """Group timed words into subtitle cues at sentence ends, pauses and reading limits."""
    line: list[Word] = []
    for i, word in enumerate(words):
        line.append(word)
        text = " ".join(w.text for w in line)
        after = words[i + 1] if i + 1 < len(words) else None
        if (
            after is None
            or word.text.endswith((".", "!", "?", "…"))
            or after.start - word.end > PAUSE
            or after.end - line[0].start > MAX_CUE_SECONDS
            or len(text) + 1 + len(after.text) > MAX_CUE_CHARS
        ):
            # Word ends mark the last token, slightly before the sound stops.
            limit = after.start if after else duration
            yield line[0].start, max(line[0].start, min(word.end + 0.3, limit)), text
            line = []


def louder(samples: audio.SampleArray) -> audio.SampleArray:
    """Raise quiet recordings. The voice detector drops part of a sentence far below -20 dBFS."""
    peak = float(np.abs(samples).max(initial=0))
    if not 0 < peak < 0.1:
        return samples
    return (samples * min(0.5 / peak, 100)).astype(np.float32)


class TinyAsr:
    """One instance serves one call at a time. The API boundary guarantees that."""

    def __init__(self, library: Path, root: Path, threads: int) -> None:
        if not library.is_file():
            raise RuntimeError(f"Missing {library.name}. Run scripts/build-tinyasr.sh")
        lib = c.CDLL(str(library))
        self.lib = lib
        ptr, text, size = c.c_void_p, c.c_char_p, c.c_size_t
        for name, result, arguments in (
            ("tinyasr_version", c.c_uint32, []),
            ("tinyasr_load", ptr, [text, size, text, size, text, size]),
            ("tinyasr_set_threads", None, [ptr, c.c_uint32]),
            ("tinyasr_file_new", ptr, [ptr, text, c.c_uint32, text, size]),
            ("tinyasr_file_push", None, [ptr, FLOATS, size]),
            ("tinyasr_file_finish", None, [ptr]),
            ("tinyasr_file_next", text, [ptr]),
            ("tinyasr_file_free", None, [ptr]),
            ("tinylid_load", ptr, [text, size]),
            ("tinylid_set_vad", c.c_int32, [ptr, text, size]),
            (
                "tinylid_detect",
                c.c_int32,
                [ptr, FLOATS, size, text, text, size, c.POINTER(c.c_float)],
            ),
        ):
            function = getattr(lib, name)
            function.restype, function.argtypes = result, arguments
        if lib.tinyasr_version() != ABI:
            raise RuntimeError("Unsupported TinyASR library version")
        vad = self._read(root, models.TINY_VAD)
        self.models = {}
        for language, name in (("vi", models.TINY_VI), ("en", models.TINY_EN)):
            data = self._read(root, name)
            error = c.create_string_buffer(512)
            handle = lib.tinyasr_load(data, len(data), vad, len(vad), error, len(error))
            if not handle:
                raise RuntimeError(f"Cannot load {name}")
            lib.tinyasr_set_threads(handle, threads)
            self.models[language] = handle
        data = self._read(root, models.TINY_LID)
        self.lid = lib.tinylid_load(data, len(data))
        if not self.lid or lib.tinylid_set_vad(self.lid, vad, len(vad)):
            raise RuntimeError(f"Cannot load {models.TINY_LID}")

    @staticmethod
    def _read(root: Path, name: str) -> bytes:
        try:
            return gzip.decompress((root / name).read_bytes())
        except (OSError, EOFError) as exc:
            raise RuntimeError(f"Missing or damaged {name}. Run python -m xspeech.models") from exc

    def detect(self, samples: audio.SampleArray) -> str:
        """Vietnamese or English. Recordings without speech count as Vietnamese."""
        found = c.create_string_buffer(32)
        score = c.c_float()
        data = np.ascontiguousarray(samples, dtype=np.float32)
        status = self.lib.tinylid_detect(
            self.lid,
            data.ctypes.data_as(FLOATS),
            len(data),
            b"vi,en",
            found,
            len(found),
            c.byref(score),
        )
        name = found.value.decode()
        return name if status == 1 and name in self.models else "vi"

    def words(self, samples: audio.SampleArray, language: str) -> list[Word]:
        error = c.create_string_buffer(512)
        job = self.lib.tinyasr_file_new(
            self.models[language], language.encode(), 0, error, len(error)
        )
        if not job:
            raise RuntimeError("TinyASR rejected the request")
        try:
            data = np.ascontiguousarray(samples, dtype=np.float32)
            self.lib.tinyasr_file_push(job, data.ctypes.data_as(FLOATS), len(data))
            self.lib.tinyasr_file_finish(job)
            found: list[Word] = []
            while (piece := self.lib.tinyasr_file_next(job)) is not None:
                for item in json.loads(piece):
                    if text := item["text"].strip():
                        found.append(Word(text, float(item["start"]), float(item["end"])))
            return found
        finally:
            self.lib.tinyasr_file_free(job)


class DongLao:
    """Preset voices only. The package describes them as synthetic, not recordings of people."""

    def __init__(self, root: Path, threads: int) -> None:
        model = root / models.DONGLAO
        if not model.is_file():
            raise RuntimeError(f"Missing {models.DONGLAO}. Run python -m xspeech.models")
        try:
            runtime = importlib.import_module("donglaotts_rs")
            catalog = importlib.import_module("donglaotts.voices")
        except ImportError as exc:
            raise RuntimeError("Missing donglaotts-rs. Run uv sync --locked") from exc
        self.tts: Any = runtime.RustTTS(model, threads=threads)
        self.voices = [VOICE_PREFIX + name for name in catalog.voice_ids()]

    def generate(self, text: str, voice: str) -> tuple[bytes, int]:
        if voice not in self.voices:
            raise ValueError("Voice disabled")
        name = voice.removeprefix(VOICE_PREFIX)
        # A fixed seed keeps repeated requests cacheable. A sentence that never
        # reached its end marker may be cut, so try once more before failing.
        for seed in (0, 1):
            result = self.tts.synthesize(text, name, seed=seed)
            samples = np.asarray(result.audio, dtype=np.float32)
            if result.eos_fired and samples.size and np.all(np.isfinite(samples)):
                pcm = (samples.clip(-1, 1) * 32767).astype("<i2").tobytes()
                return pcm, int(result.sample_rate)
        raise RuntimeError("Incomplete synthesis")
