import unittest
from unittest.mock import patch

from near_filter import choose, consensus, evaluate, examples, features, threshold_for
from near_fixtures import pairs, pronunciations


class NearSoundTests(unittest.TestCase):
    def test_pairs(self):
        lines = ["cat K AE1 T", "kat K AE0 T", "bat B AE1 T # note", "cat(2) K AE0 T",
                 "bad B AE1 D", "boat B OW1 T", "bot B AA1 T"]
        phones = pronunciations(lines)
        self.assertEqual(phones["cat"], phones["kat"])
        self.assertNotIn("cat(2)", phones)
        matched = pairs(phones, {"kat"}, 2)
        self.assertEqual(matched, pairs(pronunciations(lines[::-1]), {"kat"}, 2))
        self.assertEqual(len({w for pair in matched for w in pair}), 4)
        for left, right in matched:
            self.assertNotIn("kat", (left, right))
            self.assertEqual(sum(a != b for a, b in zip(phones[left], phones[right], strict=True)), 1)
        with self.assertRaises(ValueError):
            pairs(phones, {"bat", "bad", "boat", "bot"}, 1)

    def test_threshold(self):
        # p=0.5 for the outside transition, p>0.5 for the correct one.
        dev = [("bat", "", "cat", (0,), True), ("cat", "", "cat", (1,), False)]
        self.assertEqual(threshold_for([1], dev), 0.7)
        self.assertEqual(threshold_for([1], []), 1)
        self.assertEqual(threshold_for([1], dev[:1]), 1)

    def test_gate_counts_outside_only(self):
        test = [("bat", "", "cat", (0,), True), ("cat", "", "cat", (1,), False)]
        self.assertFalse(evaluate([1], 0.4, test, {"cat"}))
        self.assertTrue(evaluate([1], 0.5, test, {"cat"}))

    def test_features_and_guard(self):
        phones = pronunciations(["cat K AE1 T", "bat B AE1 T"])
        paths = [(0, "cat"), (-1, "bat")]
        self.assertTrue(features("bat", "cat", paths, "cat", phones)[6])
        with patch("near_filter.choose_pair", return_value="cat"):
            model = (None, phones, [0] * 13, 0.5)
            self.assertEqual(choose(model, "bat", "cat", paths, {"cat"}, set()), "bat")
            self.assertEqual(choose(model, "", "cat", paths, {"cat"}, set()), "")
            for lesson in (set(), {"cat", "bat"}):
                self.assertEqual(choose(model, "bat", "cat", paths, lesson, set()), "cat")

    def test_split_uses_one_vocabulary(self):
        rows = [dict(baseline="", wide="", alternatives=[])] * 2
        with patch("near_filter.choose_pair", return_value="") as selector:
            data = list(examples([("cat", "bat")], rows, None, {}, {"dog"}, set()))
            self.assertEqual([item[-1] for item in data], [False, True])
            self.assertEqual(selector.call_args_list[0], selector.call_args_list[1])
        with self.assertRaises(ValueError):
            list(examples([("cat", "bat")], rows, None, {}, {"bat"}, set()))

    def test_consensus_only_for_entry(self):
        with patch("near_filter.confidence.choose", return_value="cat"), \
                patch("near_filter.choose_pair", return_value="hat") as other:
            args = (None, None), "bat", "", [], {"cat"}, set()
            self.assertEqual(consensus(*args), "bat")
            other.return_value = "cat"
            self.assertEqual(consensus(*args), "cat")
            other.reset_mock()
            self.assertEqual(consensus((None, None), "bat", "", [], set(), set()), "cat")
            other.assert_not_called()
