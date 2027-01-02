"""Learn pairwise preferences including the option to keep the original."""
import argparse
import json
from functools import partial
import math
import re
from pathlib import Path

from compare import distance
from confidence import fit, main
from rerank import normalize


def options(original, wide, paths, lesson, known):
    if not paths or any(c.isdigit() for c in original) or len(original.split()) > 2:
        return {}
    scores = {}
    for score, text in paths:
        if not math.isfinite(score):
            raise ValueError("Non-finite path score")
        scores[text] = max(scores.get(text, -math.inf), score)
    peak = max(scores.values())
    vectors = {}
    for text in sorted(scores.keys() | {original}):
        if text != original and (not text or not re.fullmatch("[a-z]+( [a-z]+)?", text)):
            continue
        gap = min(8, peak - scores.get(text, peak - 8)) / 8
        words = text.split()
        keep = text == original
        vectors[text] = (keep, text == wide, text in lesson, text in known,
                         bool(words) and all(w in known for w in words), gap,
                         len(words) == 2, min(len(text), 12) / 12,
                         distance(original, text) / max(1, len(text), len(original)),
                         keep and not original, keep and original in known,
                         keep and original in lesson, keep and not wide,
                         not original and text in lesson, not original and text == wide)
    return vectors


def comparisons(vectors, reference, original):
    preferred = reference if reference in vectors else original
    for text, vector in vectors.items():
        if text != preferred:
            delta = tuple(a - b for a, b in zip(vectors[preferred], vector, strict=True))
            yield delta, True
            yield tuple(-x for x in delta), False


def select(weights, margin, original, wide, paths, lesson, known, policy="agreement"):
    vectors = options(original, wide, paths, lesson, known)
    if policy != "agreement":
        vectors.pop("", None)
    if not vectors:
        return original
    ranked = sorted(((sum(w * x for w, x in zip(weights, vector, strict=True)), text)
                     for text, vector in vectors.items()), reverse=True)
    score, winner = ranked[0]
    if winner == original or (len(ranked) > 1 and score - ranked[1][0] <= margin):
        return original
    if winner not in lesson and winner not in known:
        return original
    if winner in lesson and original not in lesson:
        if policy == "blocked" or (policy == "agreement" and winner != wide):
            return original
    return winner


def fixtures(words, records, excluded):
    seen = set(excluded)
    for directory, labels, rows in (("train", words, records), ("short", None, None)):
        if directory == "short":
            labels = json.loads(Path("short/words.json").read_text())
            rows = [json.loads(line) for line in Path("short/beams.jsonl").read_text().splitlines()]
            if len(labels) != 1000:
                raise ValueError("Expected 1000 extra labels")
        for i, (label, row) in enumerate(zip(labels, rows, strict=True)):
            parts = label.split()
            if (row["id"] != str(i) or set(parts) & seen or not parts
                    or len(set(parts)) != len(parts)):
                raise ValueError("Repeated labels or wrong fixture order")
            if directory == "short":
                pattern = "[a-z]{3,4}" if i < 600 else "[a-z]{3,4} [a-z]{3,4}"
                if not re.fullmatch(pattern, label):
                    raise ValueError("Unexpected short label")
            seen.update(parts)
            paths = [(score, normalize(t)) for score, t in row["alternatives"]]
            dev = directory == "short" and i % 5 == 4
            yield dev, label, normalize(row["baseline"]), normalize(row["wide"]), paths


def learn(words, records, lesson, known, excluded, policy="agreement"):
    data = list(fixtures(words, records, excluded))
    training_lesson = lesson | {item[1] for i, item in enumerate(data)
                                if not item[0] and i % 4 < 2}
    dev_lesson = lesson | {item[1] for i, item in enumerate(data)
                           if item[0] and i % 4 < 2}
    pairs = []
    dev = []
    for held, label, original, wide, paths in data:
        if held:
            dev.append((label, original, wide, paths))
        else:
            vectors = options(original, wide, paths, training_lesson, known)
            if policy != "agreement":
                vectors.pop("", None)
                if label not in vectors:
                    continue
            pairs.extend(comparisons(vectors, label, original))
    weights = fit(pairs)

    def utility(margin):
        score = 0
        for label, original, wide, paths in dev:
            predicted = select(weights, margin, original, wide, paths, dev_lesson, known, policy)
            if predicted != original:
                score += int(predicted == label) - 2 * int(original == label)
                if label not in dev_lesson and original not in dev_lesson and predicted in dev_lesson:
                    score -= 5
        return score, margin

    score, margin = max(utility(m) for m in (0, 0.25, 0.5, 1, 2, 4))
    print("Train", len(data) - len(dev), "dev", len(dev), "utility", score, "margin", margin)
    model = weights, margin, policy
    with Path("short/controls.jsonl").open() as stream:
        check_controls(model, lesson, known, [json.loads(line) for line in stream])
    return model


def check_controls(model, lesson, known, rows, selector=None):
    selector = selector or choose_pair
    if [row["id"] for row in rows] != [f"control{i}" for i in range(20)]:
        raise ValueError("Expected 20 ordered non-speech controls")
    for row in rows:
        paths = [(score, normalize(text)) for score, text in row["alternatives"]]
        if selector(model, normalize(row["baseline"]), normalize(row["wide"]),
                       paths, lesson, known):
            raise ValueError("Non-speech produced text")
    print("Non-speech controls passed: 20")


def choose_pair(model, *args):
    weights, margin, policy = model
    return select(weights, margin, *args, policy=policy)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--policy", choices=["agreement", "conditional", "blocked"],
                        default="agreement")
    raise SystemExit(main(partial(learn, policy=parser.parse_args().policy), choose_pair))
