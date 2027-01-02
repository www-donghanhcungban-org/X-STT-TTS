"""Build independent, synthetic training fixtures in a private benchmark directory."""
import json
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path

from compare import read, tokens


def training_words(dictionary, evaluations):
    excluded = {word for rows in evaluations for row in rows.values()
                for word in tokens(row["reference"])}
    words = {line.split()[0] for line in dictionary if line.strip()}
    eligible = (w for w in words - excluded if re.fullmatch("[a-z]{4,10}", w))
    return sorted(eligible, key=lambda w: sha256(w.encode()).digest())


def synthesize(item):
    index, word = item
    voice = ("kal16", "slt")[index % 2]
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-n", "-f", "lavfi",
                    "-i", f"flite=text={word}:voice={voice}", "-ar", "16000",
                    "-ac", "1", "-f", "s16le", f"train/{index}.pcm"], check=True)


def main():
    evaluations = [read(Path(name + ".csv")) for name in ("results", "extra", "fresh")]
    words = training_words(Path("cmu.dict").read_text().splitlines(), evaluations)[:2000]
    if len(words) != 2000:
        raise ValueError("Need 2000 distinct training words")
    Path("train").mkdir(mode=0o700)
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(synthesize, enumerate(words)))
    Path("train/words.json").write_text(json.dumps(words))


if __name__ == "__main__":
    main()
