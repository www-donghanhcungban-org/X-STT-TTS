import itertools
import string
import unittest

from pairwise import check_controls, comparisons, fixtures, options, select
from short_fixtures import controls, labels


class PairwiseTests(unittest.TestCase):
    def test_short_words(self):
        words = ["".join(t) for t in itertools.islice(
            itertools.product(string.ascii_lowercase, repeat=3), 1401)]
        result = labels(words + ["text:bad", "abc1", "aaa"], {"aaa"})
        self.assertEqual(len(result), 1000)
        self.assertEqual(len(set(" ".join(result).split())), 1400)
        self.assertNotIn("aaa", " ".join(result).split())
        self.assertEqual(result, labels(reversed(words), {"aaa"}))
        with self.assertRaises(ValueError):
            labels(words[:1399], set())

    def test_no_label_in_paths_keeps_original(self):
        vectors = {"": (1, 0), "red": (0, 1)}
        self.assertEqual(list(comparisons(vectors, "blue", "")),
                         [((1, -1), True), ((-1, 1), False)])
        self.assertEqual(list(comparisons({}, "blue", "")), [])

    def test_guard(self):
        weights = [0] * 15
        weights[2] = 3
        paths = [(0, ""), (-1, "red"), (-2, "red")]
        for original, wide in [("", ""), ("blue", "bed"), ("123", "red"),
                               ("one two three", "red")]:
            self.assertEqual(select(weights, 0, original, wide, paths, {"red"}, set()), original)
        self.assertEqual(select(weights, 0, "", "red", paths, {"red"}, set()), "red")
        self.assertEqual(select(weights, 3, "", "red", paths, {"red"}, set()), "")
        self.assertEqual(select(weights, 0, "", "red", [], {"red"}, set()), "")
        with self.assertRaises(ValueError):
            options("", "red", [(float("inf"), "red")], set(), set())

    def test_keep_and_phrase(self):
        weights = [0, 2] + [0] * 13
        paths = [(0, "a cat"), (-1, "cat")]
        self.assertEqual(select(weights, 0, "cat", "a cat", paths, {"a cat"}, set()), "a cat")
        self.assertEqual(select(weights, 0, "", "a cat", paths, set(), set()), "")
        self.assertEqual(select(weights, 0, "", "", [(0, "")], set(), set()), "")

    def test_reject_overlap(self):
        with self.assertRaises(ValueError):
            next(fixtures(["red"], [{"id": "0"}], {"red"}))
        with self.assertRaises(ValueError):
            next(fixtures(["red"], [{"id": "1"}], set()))

    def test_non_speech(self):
        rows = [dict(id=f"control{i}", baseline="", wide="", alternatives=[])
                for i, pcm in enumerate(controls()) if len(pcm) > 0]
        self.assertEqual(len(rows), 20)
        with self.assertRaises(ValueError):
            check_controls(([], 0, "agreement"), set(), set(), rows[:-1])
        rows[0]["baseline"] = "hello"
        with self.assertRaises(ValueError):
            check_controls(([], 0, "agreement"), set(), set(), rows)

    def test_conditional_blank_and_blocked_transition(self):
        args = ([0] * 15, 1, "", "", [(0, ""), (-1, "red")], {"red"}, {"red"})
        self.assertEqual(select(*args, policy="conditional"), "red")
        self.assertEqual(select(*args, policy="blocked"), "")
        self.assertEqual(select(*args, policy="agreement"), "")
        self.assertEqual(select([0] * 15, 1, "", "", [(-1, "red")],
                                set(), {"red"}, policy="blocked"), "red")
