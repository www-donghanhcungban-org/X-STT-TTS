import unittest

from second_listen import choose, uncertain


class SecondListenTests(unittest.TestCase):
    def test_only_blank_or_unknown_words_are_uncertain(self):
        lexicon, known = {"ice cream"}, {"paper", "good"}
        for text, expected in [
            ("", True), ("...", True), ("Paper.", False), ("Ice cream", False),
            ("good paper", False), ("pa per", True), ("good zzz", True),
        ]:
            self.assertEqual(uncertain(text, lexicon, known), expected, text)

    def test_wordless_second_result_keeps_the_first(self):
        self.assertEqual(choose("pa per", ""), "pa per")
        self.assertEqual(choose("pa per", "?!"), "pa per")
        self.assertEqual(choose("", "Paper."), "Paper.")


if __name__ == "__main__":
    unittest.main()
