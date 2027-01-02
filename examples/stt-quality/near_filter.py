"""Validate transitions into a lesson with a separately trained offline filter."""
import argparse
import json
from functools import partial
from pathlib import Path

import confidence
from compare import distance
from confidence import fit, main, probability
from near_fixtures import corpus
from pairwise import check_controls, choose_pair, learn
from rerank import normalize


def features(original, wide, paths, proposed, phones):
    peak = max(score for score, _ in paths)
    best = max(score for score, text in paths if text == proposed)
    rival = max((score for score, text in paths if text and text != proposed),
                default=best - 5)
    source, target = phones.get(original), phones.get(proposed)
    edits = distance(source, target) if source and target else None
    return (1, not original, proposed == wide, source is not None, target is not None,
            edits == 0, edits == 1, edits is not None and edits > 1,
            min(5, peak - best) / 5, max(-5, min(5, best - rival)) / 5,
            min(10, len(proposed)) / 10, " " in proposed,
            sum(text == proposed for _, text in paths) / len(paths))


def proposal(base, phones, original, wide, paths, lesson, known):
    answer = choose_pair(base, original, wide, paths, lesson, known)
    if original in lesson or answer not in lesson:
        return answer, None
    return answer, features(original, wide, paths, answer, phones)


def choose(model, original, wide, paths, lesson, known):
    base, phones, weights, threshold = model
    answer, vector = proposal(base, phones, original, wide, paths, lesson, known)
    if vector is not None and probability(weights, vector) <= threshold:
        return original
    return answer


def examples(groups, rows, base, phones, lesson, known):
    # A single vocabulary fixed before decoding every clip in this split.
    simulated = lesson | {first for first, _ in groups}
    if any(second in simulated for _, second in groups):
        raise ValueError("Outside label appears in the simulated lesson")
    labels = (word for pair in groups for word in pair)
    for ref, row in zip(labels, rows, strict=True):
        original = normalize(row["baseline"])
        paths = [(score, normalize(text)) for score, text in row["alternatives"]]
        answer, vector = proposal(base, phones, original, normalize(row["wide"]),
                                  paths, simulated, known)
        yield ref, original, answer, vector, ref not in simulated


def threshold_for(weights, dev):
    scored = [(probability(weights, vector), answer == ref, original == ref, outside)
              for ref, original, answer, vector, outside in dev if vector is not None]
    choices = []
    for step in range(21):
        threshold = step / 20
        accepted = [(gain, loss, outside) for score, gain, loss, outside in scored
                    if score > threshold]
        if not any(outside for _, _, outside in accepted):
            choices.append((sum(gain - 2 * loss for gain, loss, _ in accepted), threshold))
    return max(choices)[1]


def evaluate(weights, threshold, test, lesson):
    exact = [0, 0, 0]
    false = [0, 0, 0]
    transitions = 0
    for ref, original, proposed, vector, outside in test:
        transitions += vector is not None
        final = original if vector is not None and probability(weights, vector) <= threshold else proposed
        for i, text in enumerate((original, proposed, final)):
            exact[i] += text == ref
            false[i] += outside and text in lesson
    print("Test transitions", transitions)
    print("Near test (baseline, conditional, filtered) exact", exact, "false inclusions", false)
    return false[2] <= false[0]


def consensus(model, original, wide, paths, lesson, known):
    base, pointwise = model
    args = original, wide, paths, lesson, known
    answer = confidence.choose(pointwise, *args)
    if original not in lesson and answer in lesson and choose_pair(base, *args) != answer:
        return original
    return answer


def check_consensus(model, groups, rows, lesson, known):
    exact = [0, 0, 0]
    false = [0, 0, 0]
    labels = (word for pair in groups for word in pair)
    for ref, row in zip(labels, rows, strict=True):
        original = normalize(row["baseline"])
        paths = [(score, normalize(t)) for score, t in row["alternatives"]]
        args = original, normalize(row["wide"]), paths, lesson, known
        answers = original, confidence.choose(model[1], *args), consensus(model, *args)
        for i, answer in enumerate(answers):
            exact[i] += answer == ref
            false[i] += ref not in lesson and answer in lesson
    print("Near test (baseline, pointwise, consensus) exact", exact, "false inclusions", false)
    return false[2] <= false[0]


def train(words, records, lesson, known, excluded, *, agree=False):
    base = learn(words, records, lesson, known, excluded, policy="conditional")
    phones, groups = corpus()
    if json.loads(Path("near/pairs.json").read_text()) != [list(pair) for pair in groups]:
        raise ValueError("Unexpected pair manifest")
    rows = [json.loads(line) for line in Path("near/beams.jsonl").read_text().splitlines()]
    if [row["id"] for row in rows] != [str(i) for i in range(2 * len(groups))]:
        raise ValueError("Missing or reordered near-sound fixtures")

    test_lesson = lesson | {first for first, _ in groups[650:]}
    if agree:
        model = base, confidence.train(words, records, lesson, known, excluded)
        validate_silence(model, lesson, known, consensus)
        return model, check_consensus(model, groups[650:], rows[1300:], test_lesson, known)

    def split(start, end):
        return examples(groups[start:end], rows[2*start:2*end], base, phones, lesson, known)

    samples = [(vec, answer == ref) for ref, _, answer, vec, _ in split(0, 500)
               if vec is not None]
    weights = fit(samples)
    dev = list(split(500, 650))
    threshold = threshold_for(weights, dev)
    print("Development transitions", sum(row[3] is not None for row in dev))
    print("Train transitions", len(samples), "positive", sum(y for _, y in samples),
          "threshold", threshold)
    passed = evaluate(weights, threshold, split(650, 800), test_lesson)
    model = base, phones, weights, threshold
    validate_silence(model, lesson, known, choose)
    return model, passed


def validate_silence(model, lesson, known, selector):
    rows = [json.loads(line) for line in Path("short/controls.jsonl").read_text().splitlines()]
    check_controls(model, lesson, known, rows, selector)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--consensus", action="store_true")
    agree = parser.parse_args().consensus
    raise SystemExit(main(partial(train, agree=agree), consensus if agree else choose,
                          extra_gate=True))
