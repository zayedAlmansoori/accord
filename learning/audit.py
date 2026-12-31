"""Check matched, frozen cohorts as memory grows."""
from dataclasses import dataclass


@dataclass(frozen=True)
class Outcome:
    case: str
    size: int
    grader: str
    delivered: bool
    passed: bool


def audit(manifest, sizes, outcomes):
    """Map case IDs to frozen grader digests. Return all retention failures."""
    sizes = tuple(sizes)
    if not manifest or not sizes or tuple(sorted(set(sizes))) != sizes:
        raise ValueError("expected nonempty cohort and strictly growing sizes")
    if not all(manifest.values()):
        raise ValueError("missing grader")
    expected = {(case, size) for case in manifest for size in sizes}
    scores = {}
    issues = []
    for row in outcomes:
        key = row.case, row.size
        if key not in expected or key in scores:
            issues.append(("unexpected or duplicate", key))
            continue
        if row.grader != manifest[row.case] or row.delivered is not True or type(row.passed) is not bool:
            issues.append(("invalid evidence", key))
            continue
        scores[key] = row.passed
    for key in sorted(expected - scores.keys()):
        issues.append(("missing", key))
    for case in manifest:
        learned = False
        for size in sizes:
            passed = scores.get((case, size))
            if learned and passed is False:
                issues.append(("regression", (case, size)))
            learned = learned or passed is True
    return issues
