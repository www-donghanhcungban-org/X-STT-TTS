import unittest
from unittest.mock import mock_open, patch

from acoustic import (changes, decide, load_features, match, mine, phones_for,
                      targets, verify_proposal)


class AcousticTests(unittest.TestCase):
    def setUp(self):
        self.phones = {"cat": ("K", "AE", "T"), "kat": ("K", "AE", "T"),
                       "cap": ("K", "AE", "P")}
        self.prediction = {tag: 1. for tag in targets(self.phones["cat"])}

    def test_pronunciation(self):
        self.assertEqual(phones_for("cat cap", self.phones), self.phones["cat"] + self.phones["cap"])
        self.assertEqual(phones_for("cat fish", self.phones), ())
        self.assertIsNone(match({}, ("K",)))
        self.assertIsNone(match(self.prediction, ()))

    def test_miner_ignores_homophones(self):
        paths = [(0, "kat"), (-1, ""), (-2, "cap"), (-3, "cat cap")]
        positive, negative = mine("cat", paths, self.prediction, self.phones)
        self.assertTrue(positive[1])
        self.assertFalse(negative[1])
        self.assertEqual(negative[0], match(self.prediction, self.phones["cap"]))
        self.assertEqual(mine("cat", paths[:2], self.prediction, self.phones), [])
        self.assertEqual(mine("cat", paths, {}, self.phones), [])

    def test_missing_signal_preserves_original(self):
        self.assertEqual(verify_proposal("x", "cat", {"cat"}, {}, self.phones), ("x", None))
        self.assertEqual(verify_proposal("x", "cat", set(), {}, self.phones), ("cat", None))
        self.assertEqual(verify_proposal("", "fish", {"fish"}, self.prediction, self.phones),
                         ("", None))

    def test_combine(self):
        self.assertEqual(decide("", "cat", (1,), [0], .5), "")
        self.assertEqual(decide("", "cat", (1,), [1], .5, ""), "cat")
        self.assertEqual(decide("", "cat", (1,), [1], .5, "cap"), "cap")
        self.assertEqual(decide("", "cat", None, [1], .5, ""), "")
        self.assertEqual(decide("", "cat", None, [1], .5), "cat")

    def test_alignment(self):
        with patch("pathlib.Path.open", mock_open(read_data='{"id":"a","features":null}\n')):
            self.assertEqual(load_features("train", ["a"]), {"a": None})
            for ids in ([], ["b"], ["a", "b"]):
                with self.assertRaises(ValueError):
                    load_features("train", ids)
        self.assertEqual(changes({"a": {"heard": "Cat!"}}, {"a": {"heard": "cat"}}), [])
