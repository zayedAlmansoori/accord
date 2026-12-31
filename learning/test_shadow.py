import unittest
from learning.shadow import compare


class Shadow(unittest.TestCase):
    def test_suppressed_use(self):
        rows = [dict(reference=str(i), warning="risk") for i in range(18)]
        rank = dict(order=[r["reference"] for r in rows]+["a"],
                    memory=[dict(reference="a", lesson="note")],
                    pitfalls=rows, audit=dict(anchor="0"))
        panel = dict(round=1, panel="panel", used=["17"], artifact="")
        result = compare([rank], [panel], {}, [])
        self.assertEqual(result["used_outside_candidate"], 1)
        self.assertEqual(result["effects"]["17"]["effect"], "unknown")
        self.assertEqual(len(rank["order"]), 19)
