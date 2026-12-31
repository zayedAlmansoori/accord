from dataclasses import replace
import unittest

from learning.exchange import Note
from learning.lookup import Session, lookup


class Cache(unittest.TestCase):
    def test_invalidation(self):
        n = Note("lab", "a", "source", "rotate coordinates", "claim", "short")
        session = Session()
        notes = [n]
        args = ("lab", "b", n.request)
        self.assertEqual(session.get(notes, *args), (n,))
        self.assertEqual(session.get(notes, *args), (n,))
        for params in (("lab", "a", n.request), ("other", "b", n.request),
                       ("lab", "b", "other query")):
            self.assertFalse(session.get(notes, *params))
        for key in ("body", "short", "request", "author", "origin"):
            notes[0] = replace(n, **{key: "changed"})
            self.assertEqual(session.get(notes, *args), lookup(notes, *args))
        notes.clear()
        self.assertFalse(session.get(notes, *args))
        self.assertEqual(session.stats().hits, 1)
        session.clear()
        self.assertEqual(session.stats().currsize, 0)
