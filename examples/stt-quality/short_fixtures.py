"""Additional Flite development fixtures for the offline pairwise experiment."""
import json
import math
import random
import re
import struct
import subprocess
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path

from compare import read, tokens


def labels(dictionary, excluded):
    words = {line.split()[0] for line in dictionary if line.strip()}
    short = sorted((w for w in words - excluded if re.fullmatch("[a-z]{3,4}", w)),
                   key=lambda w: sha256(w.encode()).digest())
    if len(short) < 1400:
        raise ValueError("Not enough independent short words")
    return short[:600] + [" ".join(short[i:i+2]) for i in range(600, 1400, 2)]


def render(item, *, directory="short", voice=None):
    index, text = item
    voice = voice or ("rms", "awb")[index % 2]
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-n", "-f", "lavfi",
                    "-i", f"flite=text={text}:voice={voice}", "-ar", "16000",
                    "-ac", "1", "-f", "s16le", f"{directory}/{index}.pcm"], check=True)


def controls():
    rng = random.Random(33)
    for size in (4000, 8000, 16000, 24000, 32000):
        yield bytes(size * 2)
        for frequency in (220, 880):
            yield struct.pack(f"<{size}h", *(int(6000 * math.sin(math.tau * frequency * i / 16000))
                                             for i in range(size)))
        yield struct.pack(f"<{size}h", *(rng.randint(-3000, 3000) for _ in range(size)))


def main():
    excluded = set(json.loads(Path("train/words.json").read_text()))
    for name in ("results", "extra", "fresh"):
        for row in read(Path(name + ".csv")).values():
            excluded.update(tokens(row["reference"]))
    items = labels(Path("cmu.dict").read_text().splitlines(), excluded)
    Path("short").mkdir(mode=0o700)
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(render, enumerate(items)))
    for i, data in enumerate(controls()):
        Path(f"short/control{i}.pcm").write_bytes(data)
    Path("short/words.json").write_text(json.dumps(items))


if __name__ == "__main__":
    main()
