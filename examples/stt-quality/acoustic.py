"""Offline acoustic verifier using frozen TinyASR activations."""
import argparse
import json
from pathlib import Path

import confidence
from compare import compare, eligible, read, verify
from confidence import fit, probability, inputs, outside_errors, replay
from near_filter import evaluate, threshold_for
from near_fixtures import corpus
from pairwise import check_controls, choose_pair, learn
from rerank import load_beams, normalize


def candidates():
    runs, args = inputs()
    _, _, lesson, known, _ = args
    model = learn(*args, policy="conditional")
    proposals = {}
    for name, rows in runs.items():
        filename = "beam12" if name == "results" else name
        with Path(filename + ".jsonl").open() as stream:
            beams = load_beams(stream, rows)
        proposals[name] = replay(model, rows, beams, lesson, known, selector=choose_pair)
    return runs, proposals, args, model


def changes(rows, trial):
    return [k for k, row in rows.items() if normalize(row["heard"]) != trial[k]["heard"]]


def prepare(runs, proposals):
    hashes = Path("control-hashes.csv")
    verify(hashes, "864328c4bef904c6efd4cb4c6a3a30d7cb49660b2c9626cdadb49874b499326f")
    controls = read(hashes)
    manifest = read(Path("manifest.csv"))
    for name, rows in runs.items():
        keys = changes(rows, proposals[name])
        for key in keys:
            if name == "results":
                verify(Path("audio", key + ".mp3"), manifest[key]["sha256"])
            else:
                verify(Path("controls", key + ".wav"), controls[key]["wav_sha256"])
        Path("acoustic", name + ".ids").write_text("".join(k + "\n" for k in keys))
        print(name, len(keys))


def load_features(name, ids):
    data = {}
    with Path("acoustic", name + ".jsonl").open() as stream:
        for key, line in zip(ids, stream, strict=True):
            record = json.loads(line)
            if record["id"] != key or key in data:
                raise ValueError("Missing or reordered encoder outputs")
            data[key] = record["features"]
    return data


def phones_for(text, phones):
    words = text.split()
    if not words or any(w not in phones for w in words):
        return ()
    return tuple(phone for w in words for phone in phones[w])


def targets(seq):
    return {("first", seq[0]), ("last", seq[-1])} | {("any", p) for p in seq}


def head(labels, data, phones):
    import numpy as np

    items = [(data[str(i)], targets(phones[label])) for i, label in enumerate(labels)
             if label in phones and data[str(i)] is not None]
    columns = sorted(set.union(*(y for _, y in items)))
    x = np.asarray([v for v, _ in items], dtype=float)
    y = np.asarray([[p in tags for p in columns] for _, tags in items], dtype=float)
    if not np.isfinite(x).all() or x.ndim != 2:
        raise ValueError("Invalid training features")
    center = x.mean(axis=0)
    scale = x.std(axis=0).clip(min=1e-5)
    x = (x - center) / scale
    # Dual ridge regression, regularization proportional to the number of channels.
    gram = x @ x.T
    gram.flat[::len(x) + 1] += x.shape[1] * 0.25
    bias = y.mean(axis=0)
    weights = x.T @ np.linalg.solve(gram, y - bias)
    print("Acoustic head (clips, inputs, targets)", len(items), len(center), len(columns))

    def predict(values):
        if values is None:
            return {}
        v = np.asarray(values, dtype=float)
        if v.shape != center.shape or not np.isfinite(v).all():
            raise ValueError("Invalid clip features")
        prediction = ((v - center) / scale) @ weights + bias
        return dict(zip(columns, prediction.tolist(), strict=True))

    return predict


def match(prediction, seq):
    if not prediction or not seq:
        return None
    present = [prediction.get(("any", phone), 0.) for phone in seq]
    return (1, prediction.get(("first", seq[0]), 0.), prediction.get(("last", seq[-1]), 0.),
            sum(present) / len(present), min(present))


def mine(ref, paths, prediction, phones):
    positive = match(prediction, phones_for(ref, phones))
    if positive is None:
        return []
    for _, candidate in sorted(paths, reverse=True):
        seq = phones_for(candidate, phones)
        if seq and seq != phones_for(ref, phones):
            return [(positive, True), (match(prediction, seq), False)]
    return []


def training_data(directory, labels):
    rows = [json.loads(line) for line in Path(directory, "beams.jsonl").read_text().splitlines()]
    ids = [str(i) for i in range(len(labels))]
    if [r["id"] for r in rows] != ids:
        raise ValueError("Inconsistent beam IDs")
    data = load_features(directory, ids)
    for key, ref, row in zip(ids, labels, rows, strict=True):
        paths = [(s, normalize(t)) for s, t in row["alternatives"]]
        yield ref, normalize(row["baseline"]), normalize(row["wide"]), paths, data[key]


def verify_proposal(original, answer, lesson, prediction, phones):
    if original in lesson or answer not in lesson:
        return answer, None
    vector = match(prediction, phones_for(answer, phones))
    return (answer, vector) if vector is not None else (original, None)


def decide(original, answer, vector, weights, threshold, fallback=None):
    if fallback is not None and (fallback != original or vector is None):
        return fallback
    if vector is not None and probability(weights, vector) <= threshold:
        return original
    return answer


def train(args, model, pointwise):
    labels, _, lesson, known, _ = args
    phones, groups = corpus()
    if json.loads(Path("near/pairs.json").read_text()) != [list(pair) for pair in groups]:
        raise ValueError("Unexpected near-sound labels")
    predict = head(labels, load_features("train", map(str, range(len(labels)))), phones)
    short = json.loads(Path("short/words.json").read_text())
    near = [w for pair in groups for w in pair]
    short_lesson = lesson | {w for i, w in enumerate(short) if i % 5 == 4 and i % 4 < 2}
    dev_lesson = lesson | set(near[1000:1300:2])
    test_lesson = lesson | set(near[1300::2])
    samples, dev, test, fallbacks = [], [], [], []
    for directory, words in (("short", short), ("near", near)):
        for i, (ref, original, wide, paths, values) in enumerate(training_data(directory, words)):
            prediction = predict(values)
            if (directory == "short" and i % 5 != 4) or (directory == "near" and i < 1000):
                samples.extend(mine(ref, paths, prediction, phones))
                continue
            if directory == "short":
                vocab = short_lesson
            else:
                vocab = dev_lesson if i < 1300 else test_lesson
            answer = choose_pair(model, original, wide, paths, vocab, known)
            answer, vector = verify_proposal(original, answer, vocab, prediction, phones)
            bucket = test if directory == "near" and i >= 1300 else dev
            if bucket is test and pointwise is not None:
                fallbacks.append(confidence.choose(pointwise, original, wide, paths, vocab, known))
            bucket.append((ref, original, answer, vector, ref not in vocab))
    weights = fit(samples)
    threshold = threshold_for(weights, dev)
    print("Mined pairs", len(samples)//2, "dev transitions", sum(r[3] is not None for r in dev),
          "threshold", threshold)
    if pointwise is None:
        passed = evaluate(weights, threshold, test, test_lesson)
    else:
        exact = before = after = 0
        for (ref, original, answer, vector, outside), fallback in zip(test, fallbacks, strict=True):
            final = decide(original, answer, vector, weights, threshold, fallback)
            exact += final == ref
            before += outside and original in test_lesson
            after += outside and final in test_lesson
        print("Combined near exact", exact, "false inclusions", before, after)
        passed = after <= before
    return phones, predict, weights, threshold, passed


def run(runs, proposals, args, model, *, combine=False):
    pointwise = confidence.train(*args) if combine else None
    if combine:
        controls = [json.loads(line) for line in Path("short/controls.jsonl").read_text().splitlines()]
        check_controls(pointwise, args[2], args[3], controls, confidence.choose)
    phones, predict, weights, threshold, passed = train(args, model, pointwise)
    lesson = args[2]
    for name, rows in runs.items():
        source = proposals[name]
        keys = changes(rows, source)
        if combine:
            filename = "beam12" if name == "results" else name
            with Path(filename + ".jsonl").open() as stream:
                trial = replay(pointwise, rows, load_beams(stream, rows), lesson, args[3])
        else:
            trial = source
        data = load_features(name, keys)
        for k in keys:
            original = normalize(rows[k]["heard"])
            answer, vector = verify_proposal(original, source[k]["heard"], lesson,
                                             predict(data[k]), phones)
            fallback = trial[k]["heard"] if combine else None
            trial[k]["heard"] = decide(original, answer, vector, weights, threshold, fallback)
        if name == "results":
            manifest = read(Path("manifest.csv"))
            stats = compare(manifest, rows, trial)
            for group, counts in stats.items():
                print(group, dict(counts))
            passed &= eligible(stats)
            filled = [k for k in list(manifest)[:10000] if not normalize(rows[k]["heard"])
                      and trial[k]["heard"]]
            print("Filled", len(filled), "correct", sum(
                trial[k]["heard"] == normalize(rows[k]["reference"]) for k in filled))
        count, before, after = outside_errors(rows, trial, lesson)
        print(name, "outside", count, "false inclusions", before, after)
        passed &= after <= before
    print("Offline thresholds:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prepare", action="store_true")
    parser.add_argument("--combine", action="store_true")
    options = parser.parse_args()
    experiment = candidates()
    if options.prepare:
        prepare(*experiment[:2])
    else:
        raise SystemExit(run(*experiment, combine=options.combine))
