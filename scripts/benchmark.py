"""Compare installed recognizers on the same labeled or unlabeled local files."""

import argparse
import csv
import json
import math
import os
import time
from pathlib import Path

import httpx

from scripts.smoke import edits, tokens
from xspeech.api import STT


def evaluate(client: httpx.Client, manifest: Path, model: str, language: str) -> dict[str, object]:
    times = []
    duration = 0.0
    errors = total = labeled = 0
    with manifest.open(encoding="utf-8-sig", newline="") as f:
        for row in csv.DictReader(f):
            if row["language"] != language:
                continue
            file = manifest.parent / row["file"]
            content = file.read_bytes()
            before = time.monotonic()
            res = client.post(
                STT,
                files={"file": (file.name, content)},
                data={"model": model, "language": language, "response_format": "verbose_json"},
            )
            res.raise_for_status()
            times.append(time.monotonic() - before)
            result = res.json()
            duration += result["duration"]
            reference = tokens(row["reference"])
            if reference:
                errors += edits(reference, tokens(result["text"]))
                total += len(reference)
                labeled += 1
    if not times or duration <= 0:
        raise ValueError("No matching nonempty recordings")
    return {
        "model": model,
        "language": language,
        "n": len(times),
        "audio_s": round(duration, 3),
        "wall_s": round(sum(times), 3),
        "rtf": round(sum(times) / duration, 3),
        "p95_s": round(sorted(times)[math.ceil(len(times) * 0.95) - 1], 3),
        "labeled": labeled,
        "tokens": total,
        "errors": errors,
        "wer": round(errors / total, 4) if total else None,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="CSV columns: file,language,reference")
    parser.add_argument("--language", choices=["vi", "en"], required=True)
    parser.add_argument("--models", nargs="+", default=["whisper-1"])
    args = parser.parse_args()
    key = os.environ["SPEECH_API_KEY"]
    with httpx.Client(
        base_url="http://127.0.0.1:8766",
        headers={"Authorization": "Bearer " + key},
        trust_env=False,
        timeout=300,
    ) as client:
        for model in args.models:
            print(json.dumps(evaluate(client, args.manifest, model, args.language)), flush=True)


if __name__ == "__main__":
    main()
