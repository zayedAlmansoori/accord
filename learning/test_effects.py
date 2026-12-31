import hashlib
import json
import unittest
from learning.effects import evaluate


class Effects(unittest.TestCase):
    def test_pairing(self):
        row = dict(round=1, panel="matched", used=["a"], artifact="0"*64)
        self.assertEqual(evaluate([row], {"a"}, {})["a"]["effect"], "unknown")
        with self.assertRaises(ValueError):
            evaluate([row], {"b"}, {})
        evidence = {}
        pairs = []
        for i, (before, after, label) in enumerate([(1, 0, "helped"), (0, 1, "harmed"), (1, 1, "tie")]):
            p = dict(row, panel=str(i))
            proof = json.dumps(dict(round=1, panel=str(i), reference="a", frozen=str(i+1)*64,
                                    control=[before], treatment=[after])).encode()
            p["artifact"] = hashlib.sha256(proof).hexdigest()
            evidence[p["artifact"]] = proof
            pairs.append(p)
            self.assertEqual(evaluate([p, p], {"a"}, evidence)["a"]["effect"], label)
        result = evaluate(pairs, {"a"}, evidence)["a"]
        self.assertEqual(result["effect"], "mixed")
        self.assertEqual(result["pairs"], 3)
        with self.assertRaises(ValueError):
            evaluate([pairs[0], row | {"panel": "0"}], {"a"}, evidence)
        evidence[pairs[0]["artifact"]] += b"x"
        with self.assertRaises(ValueError):
            evaluate(pairs, {"a"}, evidence)
