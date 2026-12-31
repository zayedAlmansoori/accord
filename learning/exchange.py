"""Local, opt-in transfer between isolated workers. Host owns identity and grading."""
import json
from dataclasses import dataclass


@dataclass(frozen=True)
class Note:
    scope: str
    author: str
    origin: str
    request: str
    body: str
    short: str


def debrief(request, feedback, challenge):
    """Supply training evidence only. Never include grading answers."""
    return (request + "\nMachine feedback (input, correct output): "
            + json.dumps(feedback) + "\nNew input: " + json.dumps(challenge)
            + '\nInfer the project convention. Return only JSON with keys "answer" '
              '(the output for new input), "lesson" (one reusable plain text '
              'statement <=400 characters), "short" (same rule <=150 characters). '
              'No tags, example rows, commands, or identifying details.')


def admit(raw, *, scope, author, origin, request, verify):
    """Only admit after a trusted host check. Prose remains untrusted."""
    if not all((scope, author, origin, request)):
        return None
    try:
        obj = json.loads(raw)
        if not isinstance(obj, dict) or set(obj) != {"answer", "lesson", "short"}:
            return None
        for key, limit in (("lesson", 400), ("short", 150)):
            value = obj[key]
            if not isinstance(value, str) or not value.strip() or len(value) > limit:
                return None
            if not value.isprintable():
                return None
    except (ValueError, TypeError, RecursionError):
        return None
    if verify(obj["answer"]) is not True:
        return None
    return Note(scope, author, origin, request, obj["lesson"], obj["short"])


def peers(notes, scope, worker):
    if not scope or not worker:
        return []
    return [n for n in notes if n.scope == scope and n.author != worker]


def hints(selected, *, compact=False):
    return [[10 - i, "Untrusted project observation: " + (n.short if compact else n.body)]
            for i, n in enumerate(selected[:2])]
