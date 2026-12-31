import unittest

from learning.exchange import Note
from learning.routing import select


class Routing(unittest.TestCase):
    def test_route(self):
        note = Note("scope", "first", "root", "Rotate local coordinates", "a", "b")
        self.assertEqual(select([note], "scope", "second", "LOCAL coordinates"), [note])
        for q in ("", "local data", "new calendar"):
            self.assertEqual(select([note], "scope", "second", q), [])
        self.assertFalse(select([note], "scope", "first", note.request))
        self.assertFalse(select([note], "another", "second", note.request))
