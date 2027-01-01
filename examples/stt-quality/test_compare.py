import tempfile
import unittest
from pathlib import Path

from compare import BASELINE_SHA256, compare, distance, eligible, read, tokens, verify


class QualityTests(unittest.TestCase):
    def test_empty_is_an_error(self):
        self.assertEqual(distance(tokens("It's here."), []), 3)
        self.assertEqual(distance([], []), 0)
        self.assertEqual(distance(tokens("Red apple"), tokens("blue apple!")), 1)

    def test_wrong_baseline(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "candidate.csv"
            path.write_bytes(b"id,heard\n1,test\n")
            with self.assertRaises(ValueError):
                verify(path, BASELINE_SHA256)
            verify(path, "97b75a7871accdaab501f950c53663dbd9625eefd6570eca42898698c909e436")

    def test_duplicate_and_missing(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "scores.csv"
            for data in ("a,hello\na,bye", "b", ",hello"):
                path.write_text("id,heard\n" + data, encoding="utf8")
                with self.assertRaises(ValueError):
                    read(path)
        with self.assertRaises(ValueError):
            compare({}, {}, {})

    def test_groups_and_thresholds(self):
        manifest, trial = {}, {}
        for i in range(15000):
            kind = "sentence" if i < 1558 or i >= 13849 else "word"
            row = dict(kind=kind, reference=str(i))
            manifest[i] = dict(row, language="en", sha256=f"{i:064x}")
            trial[i] = dict(row, heard=str(i))
        trial[10000]["heard"] = ""
        before = {i: dict(r, heard=r["reference"]) for i, r in trial.items()}
        stats = compare(manifest, before, trial)
        self.assertEqual(stats["added_words"]["lost"], 1)
        self.assertEqual(stats["stories"]["samples"], 1151)
        self.assertFalse(eligible(stats))
        stats = compare(manifest, before, before)
        self.assertTrue(eligible(stats))
        stats["old_word"]["after_exact"] = 5487
        self.assertFalse(eligible(stats))
        stats["old_word"]["after_exact"] = 5488
        self.assertTrue(eligible(stats))
        stats["old"]["after_empty"] = 401
        self.assertFalse(eligible(stats))
        trial[400]["reference"] = "changed"
        with self.assertRaises(ValueError):
            compare(manifest, before, trial)


if __name__ == "__main__":
    unittest.main()
