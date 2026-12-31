"""Collapse deliveries by host-owned evidence root before ranking."""
from collections import defaultdict

from .exchange import peers


def confirmations(notes, scope, worker):
    """Return one representative and root count per exact observation.

    The host assigns the same origin to all copies of an evaluation.
    Conflicting records for an origin invalidate that origin. Counts
    measure distinct evidence, not agreement between different models.
    """
    roots = defaultdict(set)
    for note in notes:
        if note.scope == scope and note.origin:
            roots[note.origin].add(note)
    groups = defaultdict(list)
    for variants in roots.values():
        if len(variants) == 1:
            for n in peers(variants, scope, worker):
                groups[n.request, n.body].append(n)
    return [(group[0], len(group)) for group in groups.values()]


def unique(notes, scope, worker):
    return [n for n, _ in confirmations(notes, scope, worker)]
