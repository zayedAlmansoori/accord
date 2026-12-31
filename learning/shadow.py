"""Local, read-only observer. Never send provider requests from the comparison."""
from .balance import balance
from .effects import evaluate
from .recovery import plan


def compare(rankings, panels, evidence, attempts):
    visible, proposed, stages = set(), set(), []
    coverage = {}
    for rank in rankings:
        candidate = balance(rank)
        visible.update(rank["order"])
        proposed.update(candidate["order"])
        stages.append(candidate["balance"])
        selected = set(candidate["order"])
        for ref in rank["order"]:
            counts = coverage.setdefault(ref, dict(shown=0, retained=0))
            counts["shown"] += 1
            counts["retained"] += int(ref in selected)
    results = evaluate(panels, visible, evidence)
    for ref, stats in results.items():
        stats["exposure"] = coverage[ref]
    recovery = [plan(row, read_only=True) for row in attempts]
    return dict(stages=stages, effects=results, used=len(results),
                used_outside_candidate=len(set(results) - proposed),
                proposed_retries=recovery, simulated=True)
