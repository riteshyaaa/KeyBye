import unittest
from contextlib import redirect_stdout
from io import StringIO
from benchmark import distance, normalize, score


class BenchmarkTests(unittest.TestCase):
    def test_insert_delete_and_substitute(self):
        self.assertEqual(distance("kitten", "sitting"), 3)
        self.assertEqual(distance([], ["noise"]), 1)
        self.assertEqual(distance(["hello", "there"], []), 2)
        self.assertEqual(distance("a b c".split(), "a c d".split()), 2)

    def test_weighting_and_silence(self):
        report = StringIO()
        with redirect_stdout(report):
            errors = score(["one two three", "cat", ""], ["one two", "cat", "noise"])
        self.assertEqual(errors, [1, 0, 1])
        self.assertIn("WER 1/4", report.getvalue())
        self.assertIn("False speech on silence: 1/1", report.getvalue())
        self.assertNotIn("noise", report.getvalue())
        with self.assertRaises(ValueError):
            score(["one"], [])

    def test_case_and_punctuation_are_not_word_errors(self):
        with redirect_stdout(StringIO()):
            self.assertEqual(score(["SEND IT TODAY"], ["Send it today!"]), [0])

    def test_insertion_and_deletion_across_different_recordings(self):
        report = StringIO()
        with redirect_stdout(report):
            errors = score(["a b", "c d"], ["a", "b c d"])
        self.assertEqual(errors, [1, 1])
        self.assertIn("WER 2/4", report.getvalue())

    def test_keep_combining_marks_and_digits(self):
        self.assertEqual(normalize("हिन्दी मराठी। १२"), "हिन्दी मराठी १२")
        self.assertEqual(normalize("CAFÉ,   stop!"), normalize("cafe\u0301 stop"))


if __name__ == "__main__":
    unittest.main()
