import unittest
from learning.shared import inspect_session


class Shared(unittest.TestCase):
    def test_scope_and_counts(self):
        mode = dict(mode="open_advice", references=["private"])
        event = dict(event="proposal", ticket="secret", time=10, scope="alpha",
                     body=dict(owner="codex", recall=mode, proposal="confidential"))
        def resolve(scope, ref, cutoff):
            return "lesson" if (scope, ref, cutoff) == ("alpha", "private", 10) else None
        result = inspect_session([event], resolve)
        self.assertEqual(result["input_lessons"], 1)
        self.assertEqual(result["effect"], "unknown")
        self.assertFalse(any(x in str(result) for x in ("alpha", "private", "secret", "confidential")))
        self.assertEqual(inspect_session([dict(event, scope="beta")], resolve)["coverage"], "unknown")
        self.assertEqual(inspect_session([event], resolve), result)
        with self.assertRaises(ValueError):
            inspect_session([event, dict(event, scope="beta")], resolve)
        mode["round_no"] = 100
        self.assertIsNone(inspect_session([event], resolve))
        mode["round_no"] = None
        mode["references"] *= 2
        with self.assertRaises(ValueError):
            inspect_session([event], resolve)
        mode.clear()
        self.assertEqual(inspect_session([event], resolve)["coverage"], "unsupported")
