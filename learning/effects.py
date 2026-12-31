"""Score host-produced isolated, paired error vectors. No credit for mere use."""
import hashlib
import json
import re


def evaluate(rows, exposed, evidence):
    seen, results, cohorts = {}, {}, {}
    for row in rows:
        key = row["round"], row["panel"]
        if key in seen:
            if row != seen[key]:
                raise ValueError("conflicting panel")
            continue
        seen[key] = row
        refs = set(row["used"])
        if not refs <= exposed:
            raise ValueError("unknown reference")
        for ref in refs:
            stats = results.setdefault(ref, dict(uses=0, pairs=0, helped=0, harmed=0, ties=0))
            stats["uses"] += 1
        digest = row["artifact"]
        if digest not in evidence:
            continue
        raw = evidence[digest]
        if hashlib.sha256(raw).hexdigest() != digest:
            raise ValueError("artifact mismatch")
        proof = json.loads(raw)
        if (len(refs) != 1 or refs != {proof["reference"]} or
                (proof["round"], proof["panel"]) != key or
                not re.fullmatch("[a-f0-9]{64}", proof["frozen"])):
            raise ValueError("unmatched pair")
        before, after = proof["control"], proof["treatment"]
        if (not isinstance(before, list) or not isinstance(after, list) or not before
                or len(before) != len(after) or any(type(x) is not int or x < 0 for x in before + after)):
            raise ValueError("invalid paired errors")
        identity = proof["reference"], proof["frozen"]
        if identity in cohorts:
            if cohorts[identity] != (before, after):
                raise ValueError("changed cohort")
            continue
        cohorts[identity] = before, after
        stats = results[proof["reference"]]
        for a, b in zip(before, after):
            stats["pairs"] += 1
            stats["helped" if a > b else "harmed" if b > a else "ties"] += 1
    for stats in results.values():
        win, loss = stats["helped"], stats["harmed"]
        stats["effect"] = ("mixed" if win and loss else "helped" if win else "harmed" if loss
                           else "tie" if stats["pairs"] else "unknown")
    return results
