"""Conservative lexical retrieval from task text without topic labels."""
import re

from .exchange import peers


def terms(text):
    return set(re.findall(r"[^\W\d_]{4,}", text.casefold()))


def select(notes, scope, worker, query):
    query_terms = terms(query)
    ranked = []
    for note in peers(notes, scope, worker):
        words = terms(note.request)
        overlap = len(words & query_terms)
        if overlap >= 2:
            ranked.append((overlap / len(words), note))
    ranked.sort(key=lambda pair: pair[0], reverse=True)
    return [n for _, n in ranked[:2]]
