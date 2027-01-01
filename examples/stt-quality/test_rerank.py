import unittest

from rerank import confirmed, load_beams, select


class SelectionTests(unittest.TestCase):
    def pick(self, original, *alts, wide="paper"):
        return select(original, wide, alts, {"paper", "piper", "legal", "go"}, {"biased", "piper", "pacer"})

    def test_no_unsupported_insertions(self):
        self.assertEqual(self.pick(""), "")
        self.assertEqual(self.pick("", (0, "paper"), wide=""), "")
        self.assertEqual(self.pick("", (0, "unknown"), wide="unknown"), "")
        self.assertEqual(self.pick("", (0, "paper")), "paper")
        self.assertEqual(self.pick("", (0, ""), (-5, "paper")), "")
        self.assertEqual(self.pick("", (0, "other")), "")
        self.assertEqual(self.pick("pa per", (0, "paper"), wide=""), "pa per")
        self.assertEqual(self.pick("pa per", (0, "")), "pa per")

    def test_empty_dictionary_entry_does_not_protect_blank(self):
        self.assertEqual(select("", "paper", [(0, ""), (-1, "paper")], {"", "paper"}, {""}), "paper")

    def test_protect_original(self):
        for word in ["legal", "biased", "pacer", "p4per", "pa", "paperwork", "solid"]:
            self.assertEqual(self.pick(word, (0, "paper")), word)

    def test_ambiguous_and_duplicate_hypotheses(self):
        self.assertEqual(self.pick("pa per", (0, "paper"), (-0.2, "piper")), "pa per")
        self.assertEqual(self.pick("pa per", (0, "paper"), (-0.2, "paper")), "paper")
        self.assertEqual(self.pick("pa per", (0, "pa per"), (-4, "paper")), "paper")
        self.assertEqual(self.pick("pa per", (0, "pa per"), (-4.1, "paper")), "pa per")
        with self.assertRaises(ValueError):
            self.pick("pa per", (float("nan"), "paper"))

    def test_confirmation_needs_acoustic_winner_and_nonblank(self):
        paths = [(0, "paper"), (-2, "piper")]
        words = {"paper", "piper"}
        for before, wide, expected in [
            ("", "paper", ""), ("pa per", "", "pa per"), ("pa per", "paper", "paper"),
            ("pa per", "piper", "pa per"), ("piper", "paper", "piper"),
        ]:
            self.assertEqual(confirmed(before, wide, paths, words, words), expected)

    def test_decoder_baseline_mismatch(self):
        row = '{"id":"a","baseline":"Hi.","wide":"","alternatives":[]}'
        self.assertIn("a", load_beams([row], {"a": {"heard": "hi"}}))
        with self.assertRaises(ValueError):
            load_beams([row], {"a": {"heard": ""}})

    def test_duplicate_ids(self):
        with self.assertRaises(ValueError):
            load_beams(['{"id":"a","wide":"","alternatives":[]}'] * 2)


if __name__ == "__main__":
    unittest.main()
