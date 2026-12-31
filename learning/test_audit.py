import unittest
from dataclasses import replace

from learning.audit import Outcome, audit


class Retention(unittest.TestCase):
    def test_faults(self):
        manifest = {str(i): str(i + 1) for i in range(8)}
        sizes = [0, 2, 4, 132]
        rows = [Outcome(k, size, digest, True, True)
                for k, digest in manifest.items() for size in sizes]

        def check(batch):
            return audit(manifest, sizes, batch)

        self.assertFalse(check(rows))
        for i, row in enumerate(rows):
            rest = rows[:i] + rows[i+1:]
            self.assertTrue(check(rest))
            self.assertTrue(check(rows + [row]))
            self.assertTrue(check(rest + [replace(row, grader="other")]))
            self.assertTrue(check(rest + [replace(row, delivered=False)]))
            if row.size:
                self.assertTrue(check(rest + [replace(row, passed=False)]))
            else:
                self.assertFalse(check(rest + [replace(row, passed=False)]))
