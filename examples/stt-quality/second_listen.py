"""D-031: listen again to short blank or out-of-dictionary results with a second local model.

Needs sherpa-onnx 1.13.8, numpy and FFmpeg. References are copied, never used to choose.
"""
import argparse
import csv
import json
import re
import resource
import subprocess
import time
from pathlib import Path

from rerank import normalize

RATE = 16000
MODELS = {
    "whisper-tiny.en": "sherpa-onnx-whisper-tiny.en",
    "whisper-base.en": "sherpa-onnx-whisper-base.en",
    "moonshine-tiny": "sherpa-onnx-moonshine-tiny-en-int8",
    "moonshine-base": "sherpa-onnx-moonshine-base-en-int8",
    "parakeet-ctc": "sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000-int8",
    "parakeet-transducer": "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8",
}


def uncertain(text, lexicon, known):
    text = normalize(text)
    return not text or (text not in lexicon and any(word not in known for word in text.split()))


def choose(first, second):
    """Keep the first result unless the second model produced words."""
    return second if second and normalize(second) else first


def load(name, root):
    import sherpa_onnx

    folder = root / MODELS[name]

    def one(pattern):
        found = list(folder.glob(pattern))
        if len(found) != 1:
            raise ValueError(f"Expected one {pattern} in {folder}")
        return str(found[0])

    make = sherpa_onnx.OfflineRecognizer
    if name.startswith("whisper"):
        return make.from_whisper(
            encoder=one("*-encoder.int8.onnx"), decoder=one("*-decoder.int8.onnx"),
            tokens=one("*-tokens.txt"), language="en", num_threads=2)
    if name.startswith("moonshine"):
        return make.from_moonshine(
            preprocessor=one("preprocess.onnx"), encoder=one("encode.int8.onnx"),
            uncached_decoder=one("uncached_decode.int8.onnx"),
            cached_decoder=one("cached_decode.int8.onnx"), tokens=one("tokens.txt"), num_threads=2)
    if name == "parakeet-ctc":
        return make.from_nemo_ctc(model=one("model.int8.onnx"), tokens=one("tokens.txt"), num_threads=2)
    return make.from_transducer(
        encoder=one("encoder.int8.onnx"), decoder=one("decoder.int8.onnx"),
        joiner=one("joiner.int8.onnx"), tokens=one("tokens.txt"),
        model_type="nemo_transducer", num_threads=2)


def main():
    import numpy

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", choices=MODELS)
    for name in ("models", "results", "audio", "extension", "dictionary", "cmudict", "output"):
        parser.add_argument(name, type=str if name == "extension" else Path)
    args = parser.parse_args()
    lexicon = {normalize(line) for line in args.dictionary.read_text(encoding="utf8").splitlines()}
    known = {normalize(re.sub(r"\(\d+\)$", "", line.split()[0]))
             for line in args.cmudict.read_text(encoding="utf8").splitlines()
             if line and not line.startswith(";;;")}
    known.discard("")
    with args.results.open(encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.DictReader(stream))
    recognizer = load(args.model, args.models)
    times, output = [], []
    for row in rows:
        text = row["heard"]
        if uncertain(text, lexicon, known):
            if not re.fullmatch(r"[A-Za-z0-9_-]+", row["id"]):
                raise ValueError(f"Invalid ID {row['id']!r}")
            path = args.audio / f"{row['id']}.{args.extension}"
            raw = subprocess.run(
                ["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"],
                check=True, capture_output=True).stdout
            samples = numpy.frombuffer(raw, dtype=numpy.float32)
            if len(samples) <= 2 * RATE:
                start = time.perf_counter()
                stream = recognizer.create_stream()
                stream.accept_waveform(RATE, samples)
                recognizer.decode_stream(stream)
                times.append(time.perf_counter() - start)
                text = choose(text, stream.result.text.strip())
        output.append((row["id"], row["kind"], row["reference"], text))
    with args.output.open("x", encoding="utf8", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(("id", "kind", "reference", "heard"))
        writer.writerows(output)
    times.sort()
    print(json.dumps({
        "model": args.model, "second_calls": len(times),
        "p50_ms": round(1000 * times[len(times) // 2]) if times else None,
        "p95_ms": round(1000 * times[int(len(times) * 0.95)]) if times else None,
        "peak_rss_mb": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss // 1024,
    }))


if __name__ == "__main__":
    main()
