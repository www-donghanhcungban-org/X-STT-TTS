"""Measure local Vietnamese speech with the same settings in a fresh Linux process."""

import argparse
import csv
import json
import os
import resource
import statistics
import sys
import time
from pathlib import Path

from xspeech.engine import Engine

from .smoke import edits, tokens


def peak_mib() -> int:
    return round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024)


def measure(manifest: Path, repeats: int, model: str) -> dict[str, object]:
    if sys.platform != "linux" or os.getenv("SPEECH_DEVICE", "cpu") != "cpu":
        raise ValueError("Use Linux CPU with this profiler")
    if not 1 <= repeats <= 30:
        raise ValueError("Expected 1 to 30 repeats")
    with manifest.open(encoding="utf-8-sig", newline="") as f:
        rows = [row for row in csv.DictReader(f) if row["language"] == "vi"]
    prompt = next((row["reference"] for row in rows if tokens(row["reference"])), "")
    if not prompt or len(prompt) > 4000:
        raise ValueError("Supply at least one short Vietnamese reference for TTS")
    start = time.monotonic()
    engine = Engine()
    startup = time.monotonic() - start
    load_memory = peak_mib()
    if model not in engine.stt_models:
        raise ValueError("Model must be enabled in the selected profile")
    voice = "dl-bich-tinh" if model == "tinyasr" else "vi-vais"
    times: list[float] = []
    synthesis: list[float] = []
    errors: list[int] = []
    units = sum(len(tokens(row["reference"])) for row in rows)
    for _ in range(repeats):
        elapsed = 0.0
        error_count = 0
        for row in rows:
            data = (manifest.parent / row["file"]).read_bytes()
            start = time.monotonic()
            result = engine.transcribe(data, "vi", model)
            elapsed += time.monotonic() - start
            reference = tokens(row["reference"])
            if reference:
                error_count += edits(reference, tokens(result.text))
        times.append(round(elapsed, 3))
        errors.append(error_count)
        start = time.monotonic()
        engine.speak(prompt, voice, "mp3", 1.0)
        synthesis.append(round(time.monotonic() - start, 3))
    return {
        "profile": os.getenv("SPEECH_PROFILE", "bilingual"),
        "model": model,
        "threads": int(os.getenv("SPEECH_THREADS", "2")),
        "startup_s": round(startup, 3),
        "load_peak_mib": load_memory,
        "peak_mib": peak_mib(),
        "recordings": len(rows),
        "tokens": units,
        "edits": errors,
        "stt_s": times,
        "tts_s": synthesis,
        "median_stt_s": statistics.median(times),
        "median_tts_s": statistics.median(synthesis),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--model", default="zipformer-vi")
    args = parser.parse_args()
    print(json.dumps(measure(args.manifest, args.repeats, args.model)))


if __name__ == "__main__":
    main()
