"""Offline experiment only. Never use the reference transcript to select a hypothesis."""
import argparse
import csv
import json
import math
import re
from pathlib import Path

from compare import distance, read, tokens


def normalize(text):
    return " ".join(tokens(text))


def select(original, wide, alternatives, lexicon, known):
    """Inputs are normalized text and pairs of (natural log score, normalized text)."""
    if not alternatives or any(c.isdigit() for c in original):
        return original
    if original and (original in lexicon or original in known):
        return original
    if not wide:
        return original
    scores = {}
    for score, text in alternatives:
        if not math.isfinite(score):
            raise ValueError("Non-finite hypothesis score")
        if text:
            scores[text] = max(score, scores.get(text, -math.inf))
    if not scores:
        return original
    if not original:
        if wide not in scores or (wide not in known and wide not in lexicon):
            return ""
        peak = max(score for score, _ in alternatives)
        return wide if peak - scores[wide] <= 4 else ""
    best = max(scores.values())
    source = original.replace(" ", "")
    if len(source) < 3:
        return original
    candidates = []
    for text, score in scores.items():
        gap = best - score
        if text not in lexicon or gap > 4:
            continue
        target = text.replace(" ", "")
        if 4 * len(target) < 3 * len(source):
            continue
        if target[0] != source[0] and distance(source, target) > 1:
            continue
        candidates.append((score, text))
    candidates.sort(reverse=True)
    if not candidates or (len(candidates) > 1 and candidates[0][0] - candidates[1][0] < 1):
        return original
    return candidates[0][1]


def load_beams(stream):
    beams = {}
    for line in stream:
        row = json.loads(line)
        key = row["id"]
        if not key or key in beams or len(row["alternatives"]) > 12:
            raise ValueError("Invalid ID or beam size")
        beams[key] = normalize(row["wide"]), [
            (score, normalize(text)) for score, text in row["alternatives"]
        ]
    return beams


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("baseline", "beams", "dictionary", "cmudict", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    lexicon = {normalize(line) for line in args.dictionary.read_text(encoding="utf8").splitlines()}
    known = {normalize(re.sub(r"\(\d+\)$", "", line.split()[0]))
             for line in args.cmudict.read_text(encoding="utf8").splitlines() if line.strip()}
    lexicon.discard("")
    known.discard("")
    baseline = read(args.baseline)
    with args.beams.open(encoding="utf8") as stream:
        beams = load_beams(stream)
    if not baseline or baseline.keys() != beams.keys():
        raise ValueError("Provide one beam record per baseline ID, including unchanged clips")
    output = []
    for key, row in baseline.items():
        wide, alternatives = beams[key]
        text = select(normalize(row["heard"]), wide, alternatives, lexicon, known)
        output.append((key, row["kind"], row["reference"], text))
    with args.output.open("x", encoding="utf8", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(("id", "kind", "reference", "heard"))
        writer.writerows(output)


if __name__ == "__main__":
    main()
