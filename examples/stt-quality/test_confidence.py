import unittest

from confidence import ceiling, choose, features, fit, outside_errors, probability, replay, train
from synthesize import training_words


class ConfidenceTests(unittest.TestCase):
    def test_independent_words(self):
        data = [{"a": {"reference": "A small, red flower!"}}]
        self.assertEqual(training_words(["small S", "flower F", "stone S", "stone S",
                                         "can't K", "one W", "test:foo X"], data), ["stone"])

    def test_rejects_leaks_and_wrong_order(self):
        for words, excluded, records in [(["stone"], {"stone"}, [{"id": "0"}]),
                                         (["rock", "rock"], set(), [{"id": "0"}, {"id": "1"}]),
                                         (["book"], set(), [{"id": "1"}])]:
            with self.assertRaises(ValueError):
                train(words, records, set(), set(), excluded)

    def test_logistic(self):
        samples = [((1, 1), True), ((1, -1), False)]
        weights = fit(samples)
        self.assertGreater(probability(weights, (1, 1)), 0.5)
        self.assertLess(probability(weights, (1, -1)), 0.5)
        with self.assertRaises(ValueError):
            fit(samples[:1])

    def test_paths(self):
        paths = [(0, ""), (-1, "book"), (-2, "book"), (-6, "rock")]
        self.assertEqual([t for t, _ in features("", "book", paths, set(), set())], ["book"])
        with self.assertRaises(ValueError):
            list(features("", "", [(float("nan"), "")], set(), set()))

    def test_fallback(self):
        weights = [3] + [0] * 10
        for original, wide, paths in [("x2", "book", [(0, "book")]),
                                      ("a book", "book", [(0, "book")]),
                                      ("look", "", [(0, "book")]),
                                      ("look", "book", []),
                                      ("look", "book", [(0, "book"), (0, "cook")]),
                                      ("look", "other", [(0, "other")])]:
            self.assertEqual(choose(weights, original, wide, paths, {"book"}, set()), original)
        self.assertEqual(choose(weights, "", "book", [(0, "book")], {"book"}, set()), "book")
        self.assertEqual(choose([-3] + weights[1:], "", "book", [(0, "book")], {"book"}, set()), "")

    def test_outside_only_counts_words(self):
        rows = {k: dict(kind=k, reference="new", heard="") for k in ("word", "sentence")}
        trial = {k: dict(row, heard="book") for k, row in rows.items()}
        self.assertEqual(outside_errors(rows, trial, {"book"}), (1, 0, 1))
        with self.assertRaises(ValueError):
            replay([], rows, {}, set(), set())

    def test_end_to_end_without_evaluation_labels(self):
        records = [{"id": "0", "baseline": "cook", "wide": "book",
                    "alternatives": [(0, "book"), (-3, "cook")]}]
        records.append({"id": "1", "baseline": "cold", "wide": "gold",
                        "alternatives": [(0, "gold"), (-3, "cold")]})
        lesson = {"book", "gold"}
        weights = train(["book", "gold"], records, lesson, {"cook", "cold"}, set())
        beams = {"sample": ("book", records[0]["alternatives"])}
        rows = {"sample": {"heard": "cook"}}
        result = replay(weights, rows, beams, lesson, {"cook"})
        self.assertEqual(result["sample"]["heard"], "book")
        self.assertEqual(rows["sample"]["heard"], "cook")

    def test_ceiling_counts_words_and_sentence_errors_separately(self):
        rows = {"a": dict(reference="a book", kind="word", heard=""),
                "b": dict(reference="one two", kind="sentence", heard="one")}
        beams = {"a": ("book", [(-8, "a book")]), "b": ("", [])}
        self.assertEqual(ceiling(rows, beams), (1, 1))
