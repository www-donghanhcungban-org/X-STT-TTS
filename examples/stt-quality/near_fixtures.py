"""Build disjoint near-sound pairs for a local synthetic experiment."""
import json
import re
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path

from compare import read, tokens
from rerank import normalize
from short_fixtures import render


def pronunciations(lines):
    result = {}
    for line in lines:
        fields = line.partition("#")[0].split()
        if len(fields) >= 2 and re.fullmatch("[a-z]+", fields[0]):
            result[fields[0]] = tuple(phone.rstrip("012") for phone in fields[1:])
    return result


def pairs(phones, excluded, count):
    pending = {}
    used = set()
    output = []
    for word in sorted(phones.keys() - excluded, key=lambda w: sha256(w.encode()).digest()):
        sounds = phones[word]
        if not 3 <= len(sounds) <= 7 or not 3 <= len(word) <= 9:
            continue
        for i in range(len(sounds)):
            key = sounds[:i] + ("*",) + sounds[i+1:]
            other = pending.get(key)
            if other is None or other in used:
                pending[key] = word
            elif phones[other] != sounds:
                output.append((other, word))
                used.update((other, word))
                if len(output) == count:
                    return output
                break
    raise ValueError("Insufficient independent pairs")


def corpus():
    excluded = {normalize(w) for w in Path("dictionary.txt").read_text().splitlines()}
    for directory in ("train", "short"):
        for text in json.loads(Path(directory, "words.json").read_text()):
            excluded.update(tokens(text))
    for name in ("results", "extra", "fresh"):
        for row in read(Path(name + ".csv")).values():
            excluded.update(tokens(row["reference"]))
    phones = pronunciations(Path("cmu.dict").read_text().splitlines())
    return phones, pairs(phones, excluded, 800)


def generate(item):
    index, _ = item
    voice = ("slt", "rms", "awb", "kal16")[(index // 2) % 4]
    render(item, directory="near", voice=voice)


if __name__ == "__main__":
    _, groups = corpus()
    Path("near").mkdir(mode=0o700)
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(generate, enumerate(w for pair in groups for w in pair)))
    Path("near/pairs.json").write_text(json.dumps(groups))
