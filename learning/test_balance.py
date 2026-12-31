import unittest
from learning.balance import balance


class Balance(unittest.TestCase):
    def test_ranking(self):
        for size in (2, 8):
            warnings = [dict(reference=str(i), warning="w", status="active") for i in range(18)]
            notes = [dict(reference=str(i+20), lesson="l") for i in range(size)]
            rows = warnings + notes
            ranked = dict(memory=notes, pitfalls=warnings, order=[x["reference"] for x in rows],
                          audit=dict(anchor="17"))
            result = balance(ranked, 20)
            self.assertEqual(len(result["pitfalls"]), 10)
            self.assertEqual(len(result["memory"]), size)
            self.assertIn("17", result["order"])
            self.assertEqual(len(ranked["pitfalls"]), 18)
            self.assertEqual(balance(ranked, 0)["order"], [])
            self.assertEqual(balance(ranked, 1)["order"], ["17"])
            warnings[3]["status"] = "disputed"
            self.assertEqual(set(balance(ranked, 2)["order"]), {"17", "3"})
            warnings[3]["status"] = "active"
            self.assertEqual(len(balance(dict(ranked, memory=[], order=ranked["order"][:18]), 20)["order"]), 18)
