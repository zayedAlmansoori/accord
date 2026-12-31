import json
import unittest

from learning.exchange import admit, debrief, peers


class Exchange(unittest.TestCase):
    def test_proof(self):
        args = dict(scope="one", author="a", origin="source", request="q",
                    verify=lambda x: x == [1])
        raw = dict(answer=[1], lesson="example", short="brief")
        note = admit(json.dumps(raw), **args)
        self.assertEqual(peers([note], "one", "b"), [note])
        self.assertFalse(peers([note], "two", "b"))
        self.assertFalse(peers([note], "one", "a"))
        for change in (dict(answer=[]), dict(short=""), dict(lesson="x\ny"),
                       dict(tags=[]), dict(short="x"*151)):
            self.assertIsNone(admit(json.dumps(raw | change), **args))
        self.assertIsNone(admit("bad", **args))
        self.assertIn("challenge", debrief("question", [], "challenge"))
