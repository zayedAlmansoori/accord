"""Session-local cache for small immutable snapshots, never model outputs."""
from functools import lru_cache

from .provenance import unique
from .routing import select


def lookup(notes, scope, worker, query):
    return tuple(select(unique(notes, scope, worker), scope, worker, query))


class Session:
    """Use one per trusted session. Clear on revocation or session end."""

    def __init__(self):
        self._get = lru_cache(maxsize=32)(lookup)

    def get(self, notes, scope, worker, query):
        snapshot = tuple(n for n in notes if n.scope == scope)
        return self._get(snapshot, scope, worker, query)

    def clear(self):
        self._get.cache_clear()

    def stats(self):
        return self._get.cache_info()
