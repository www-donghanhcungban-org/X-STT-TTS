"""Compare two runs of the English DHCB benchmark without exporting transcripts."""
import argparse
import csv
import hashlib
import re
import unicodedata
from collections import Counter
from pathlib import Path


# Exact export, including row order and the boundary of the original 10,000.
MANIFEST_SHA256 = "c4fb4a0a0ef2aaf28b19aad9bac16e298d5cc117fd9bca2c2ed4a438133ff547"


BASELINE_SHA256 = "34cc1f877255a368c1e9f5d7fa952c842faa6b93151aade7e8e36e2d9dfa6764"


def verify(path, digest):
    if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        raise ValueError(f"File does not match the frozen b524ddd export: {path.name}")


def tokens(text):
    return re.findall(r"[^\W_]+", unicodedata.normalize("NFC", text).lower())


def distance(a, b):
    prev = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        row = [i]
        for j, y in enumerate(b, 1):
            row.append(min(prev[j] + 1, row[-1] + 1, prev[j-1] + (x != y)))
        prev = row
    return prev[-1]


def read(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream)
        fields = reader.fieldnames or []
        if len(set(fields)) != len(fields):
            raise ValueError("Duplicate column")
        data = {}
        for row in reader:
            key = row["id"]
            if not key or key in data or None in row or None in row.values():
                raise ValueError(f"Malformed or duplicate row at line {reader.line_num}")
            data[key] = row
        return data


def compare(manifest, baseline, trial):
    if len(manifest) != 15000 or manifest.keys() != baseline.keys() or manifest.keys() != trial.keys():
        raise ValueError("Expected the same 15,000 unique IDs in all three files")
    seen, audio = set(), set()
    stats = {}
    for i, (key, source) in enumerate(manifest.items()):
        kind = source["kind"]
        expected = "sentence" if i < 1558 or i >= 13849 else "word"
        ref = tuple(tokens(source["reference"]))
        sha = source["sha256"]
        if (not ref or ref in seen or sha in audio or not re.fullmatch("[a-f0-9]{64}", sha)
                or kind != expected or source["language"] != "en"):
            raise ValueError(f"Invalid manifest at position {i + 1}")
        seen.add(ref)
        audio.add(sha)
        counts = Counter(samples=1, words=len(ref))
        for label, run in (("before", baseline), ("after", trial)):
            row = run[key]
            if row["reference"] != source["reference"] or row["kind"] != kind:
                raise ValueError(f"Reference mismatch at position {i + 1}")
            heard = tuple(tokens(row["heard"]))
            counts[label + "_exact"] = int(heard == ref)
            counts[label + "_empty"] = int(not heard)
            counts[label + "_errors"] = distance(ref, heard)
        counts["lost"] = int(counts["before_exact"] > counts["after_exact"])
        counts["gained"] = int(counts["before_exact"] < counts["after_exact"])
        groups = ["all", "old" if i < 10000 else "added_words" if i < 13849 else "stories"]
        if i < 10000:
            groups.append("old_" + kind)
        for group in groups:
            stats.setdefault(group, Counter()).update(counts)
    return stats


def eligible(stats):
    old = stats["old"]
    # Integer comparisons avoid rounding a near miss into a pass.
    if (100 * stats["old_word"]["after_exact"] < 65 * stats["old_word"]["samples"]
            or old["after_errors"] * 100 > 26 * old["words"]
            or old["after_empty"] * 100 > 4 * old["samples"]
            or stats["old_sentence"]["after_exact"] < 1177
            or stats["old_sentence"]["after_errors"] > 589):
        return False
    for group in ("added_words", "stories"):
        c = stats[group]
        if (c["after_exact"] < c["before_exact"] or c["after_errors"] > c["before_errors"]
                or c["after_empty"] > c["before_empty"]):
            return False
    return True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("manifest", "baseline", "trial"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    try:
        verify(args.manifest, MANIFEST_SHA256)
        verify(args.baseline, BASELINE_SHA256)
        results = compare(read(args.manifest), read(args.baseline), read(args.trial))
    except (ValueError, KeyError, OSError, csv.Error) as exc:
        parser.error(str(exc))
    for name, counts in results.items():
        print(name, dict(counts))
    print("Quality thresholds:", "PASS" if eligible(results) else "FAIL")
    raise SystemExit(0 if eligible(results) else 1)
