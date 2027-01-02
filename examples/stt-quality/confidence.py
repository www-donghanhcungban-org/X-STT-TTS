"""Fit a local word confidence model, then replay frozen offline hypotheses."""
import json
import math
import re
from pathlib import Path

from compare import (BASELINE_SHA256, MANIFEST_SHA256, compare, distance, eligible,
                     read, verify)
from rerank import load_beams, normalize


def features(original, wide, paths, lesson, known):
    scores = {}
    for score, text in paths:
        if not math.isfinite(score):
            raise ValueError("Invalid score")
        scores[text] = max(scores.get(text, -math.inf), score)
    if not scores:
        return
    peak = max(scores.values())
    for text, score in scores.items():
        if not text or peak - score > 5:
            continue
        yield text, (1, text == original, text == wide, text in lesson, text in known,
                     not original, (score - peak) / 5, min(len(text), 10) / 10,
                     distance(original, text) / max(len(original), len(text)),
                     " " in text, original in known)


def probability(weights, vector):
    value = sum(w * x for w, x in zip(weights, vector, strict=True))
    return 1 / (1 + math.exp(-max(-50, value)))


def fit(samples):
    if {label for _, label in samples} != {False, True}:
        raise ValueError("Training requires both positive and negative examples")
    weights = [0.] * len(samples[0][0])
    for epoch in range(20):
        rate = 0.08 / (1 + epoch)
        for vector, label in samples:
            error = label - probability(weights, vector)
            for i, x in enumerate(vector):
                weights[i] += rate * (error * x - 0.001 * weights[i])
    return weights


def choose(weights, original, wide, paths, lesson, known):
    if not wide or any(c.isdigit() for c in original) or " " in original:
        return original
    ranked = sorted(((probability(weights, vector), text)
                     for text, vector in features(original, wide, paths, lesson, known)),
                    reverse=True)
    if not ranked:
        return original
    score, text = ranked[0]
    if score < 0.5 or (len(ranked) > 1 and score - ranked[1][0] < 0.2):
        return original
    return text if text in known or text in lesson else original


def train(words, records, lesson, known, excluded):
    ids = [str(i) for i in range(len(words))]
    if len(set(words)) != len(words) or set(words) & excluded:
        raise ValueError("Duplicate or overlapping training labels")
    if [r["id"] for r in records] != ids:
        raise ValueError("Incomplete or reordered training fixtures")
    simulated = lesson | {w for i, w in enumerate(words) if i % 4 < 2}
    samples = []
    for label, row in zip(words, records, strict=True):
        paths = [(score, normalize(text)) for score, text in row["alternatives"]]
        candidates = features(normalize(row["baseline"]), normalize(row["wide"]),
                              paths, simulated, known)
        samples.extend((vector, text == label) for text, vector in candidates)
    return fit(samples)


def replay(weights, rows, beams, lesson, known, *, selector=choose):
    if rows.keys() != beams.keys() or not rows:
        raise ValueError("Missing or extra fixtures")
    return {key: dict(row, heard=selector(weights, normalize(row["heard"]), *beams[key],
                                        lesson, known)) for key, row in rows.items()}


def ceiling(rows, beams):
    """Diagnostic upper bound only. Never pass the chosen answers back to replay."""
    exact = errors = 0
    for key, row in rows.items():
        ref = normalize(row["reference"]).split()
        options = {normalize(row["heard"]), beams[key][0]}
        options.update(text for _, text in beams[key][1])
        best = min(distance(ref, text.split()) for text in options)
        errors += best
        exact += int(best == 0 and row["kind"] == "word")
    return exact, errors


def outside_errors(rows, trial, lesson):
    outside = [k for k, row in rows.items()
               if row["kind"] == "word" and normalize(row["reference"]) not in lesson]
    before, after = [sum(normalize(run[k]["heard"]) in lesson for k in outside)
                     for run in (rows, trial)]
    return len(outside), before, after


def inputs():
    verify(Path("manifest.csv"), MANIFEST_SHA256)
    verify(Path("results.csv"), BASELINE_SHA256)
    for line in Path(__file__).with_name("fixtures.sha256").read_text().splitlines():
        digest, name = line.split()
        verify(Path(name), digest)
    runs = {name: read(Path(name + ".csv")) for name in ("results", "extra", "fresh")}
    excluded = {w for rows in runs.values() for row in rows.values()
                for w in normalize(row["reference"]).split()}
    lesson = {normalize(w) for w in Path("dictionary.txt").read_text().splitlines()} - {""}
    known = {normalize(re.sub(r"\(\d+\)$", "", line.split()[0]))
             for line in Path("cmu.dict").read_text().splitlines() if line.strip()} - {""}
    words = json.loads(Path("train/words.json").read_text())
    if len(words) != 2000 or any(not re.fullmatch("[a-z]{4,10}", w) for w in words):
        raise ValueError("Expected 2000 synthetic words")
    records = [json.loads(line) for line in Path("train/beams.jsonl").read_text().splitlines()]
    return runs, (words, records, lesson, known, excluded)


def main(trainer=train, selector=choose, *, extra_gate=False):
    runs, arguments = inputs()
    _, _, lesson, known, _ = arguments
    weights = trainer(*arguments)
    passed = True
    if extra_gate:
        weights, passed = weights
    for name, rows in runs.items():
        filename = "beam12" if name == "results" else name
        with Path(filename + ".jsonl").open() as stream:
            beams = load_beams(stream, rows)
        trial = replay(weights, rows, beams, lesson, known, selector=selector)
        if name == "results":
            stats = compare(read(Path("manifest.csv")), rows, trial)
            for group, counts in stats.items():
                print(group, dict(counts))
            passed &= eligible(stats)
            old = {key: rows[key] for key in list(read(Path("manifest.csv")))[:10000]}
            blanks = [k for k, row in old.items() if not normalize(row["heard"])]
            recovered = [k for k in blanks if normalize(trial[k]["heard"])]
            correct = sum(normalize(trial[k]["heard"]) == normalize(old[k]["reference"])
                          for k in recovered)
            print("Old blanks filled", len(recovered), "correct", correct)
            print("Oracle old (exact items, errors)", ceiling(old, beams))
        count, before, after = outside_errors(rows, trial, lesson)
        print(name, "outside", count, "false inclusions", before, after)
        passed &= after <= before
    print("Offline thresholds:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
