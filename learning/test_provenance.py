from dataclasses import replace
import unittest

from learning.exchange import Note
from learning.provenance import confirmations


class Evidence(unittest.TestCase):
    def test_counts(self):
        n = Note("lab", "a", "source", "q", "claim", "short")
        other = replace(n, origin="second")
        for count in (1, 2, 128):
            copies = [n] * count
            self.assertEqual(confirmations(copies, "lab", "b"), [(n, 1)])
            self.assertEqual(confirmations(copies + [other], "lab", "b"), [(n, 2)])
            for conflict in (replace(n, body="changed"), replace(n, author="b")):
                self.assertFalse(confirmations(copies + [conflict], "lab", "b"))
        self.assertFalse(confirmations([n], "lab", "a"))
