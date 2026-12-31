import hashlib
import unittest
from learning.recovery import recover


class Recovery(unittest.TestCase):
    def test_terminal(self):
        busy = dict(ok=False, context_ok=True, error="busy", attempted=False, fallback=False,
                    actual_route=None, dispatch_count=None, before={"jobs": 1},
                    dispatch_state="pending_or_interrupted", max_tokens=1536, token_estimate=24)
        length = dict(busy, attempted=True, actual_route="native", native_ack=True,
                      dispatch_state="sent", dispatch_count=1, request_delta=1, route_delta=[0, 1],
                      before=dict(pid=4, jobs=0), after=dict(pid=4, jobs=0), truncated=True,
                      contention=False, finish="length", error="ValueError")
        calls = []
        def send(prompt, grant):
            calls.append((prompt, grant))
            return {"ok": False, "error": "busy"}
        def run(row, **kw):
            return recover(row, b"q", hashlib.sha256(b"q").hexdigest(), send, lambda _: None,
                           read_only=True, **kw)
        for row in (busy, length):
            self.assertEqual(run(row)["status"], "failed")
        self.assertEqual(calls, [(b"q", 1536), (b"q", 3072)])
        for change in [dict(native_ack=False), dict(fallback=True), dict(finish="partial"),
                       dict(error="timeout"), dict(dispatch_state="uncertain"), dict(contention=True),
                       dict(dispatch_count=2), dict(token_estimate=260000), dict(telemetry_error="bad"),
                       dict(error="refused"), dict(after={})]:
            self.assertEqual(run(length | change)["status"], "hold")
        self.assertEqual(run(busy, attempt=1)["status"], "hold")
        self.assertEqual(run(busy | dict(attempted=True))["status"], "hold")
        self.assertEqual(len(calls), 2)
        for row in (busy, length):
            def success(prompt, grant):
                return dict(ok=True, validation=True, finish="stop", truncated=False)
            digest = hashlib.sha256(b"q").hexdigest()
            self.assertEqual(recover(row, b"q", digest, success, lambda _: None, read_only=True)["status"], "verified")
            self.assertEqual(recover(row, b"changed", digest, success, lambda _: None, read_only=True)["status"], "hold")
            self.assertEqual(recover(row, b"q", digest, success, lambda _: None)["status"], "hold")
