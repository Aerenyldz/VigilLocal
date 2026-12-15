import unittest

from fetch_tranco import extract_top


class ExtractTopTest(unittest.TestCase):
    def test_lowercases_dedupes_and_limits(self):
        csv = "1,google.com\n2,Example.COM\n3,google.com\n\n4,ornek.net\n"
        self.assertEqual(extract_top(csv, 10), ["google.com", "example.com", "ornek.net"])
        self.assertEqual(extract_top(csv, 2), ["google.com", "example.com"])

    def test_ignores_malformed_lines(self):
        self.assertEqual(extract_top("bozuk satir\n1,a.com\n,\n", 10), ["a.com"])


if __name__ == "__main__":
    unittest.main()
