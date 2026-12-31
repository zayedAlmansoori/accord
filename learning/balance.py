"""Post-process a trusted, scope-filtered adaptive ranking without padding."""
def balance(ranked, budget=20):
    if type(budget) is not int or budget < 0:
        raise ValueError("invalid budget")
    memory = {x["reference"]: x for x in ranked["memory"]}
    risks = {x["reference"]: x for x in ranked["pitfalls"]}
    order = ranked["order"]
    if memory.keys() & risks.keys() or len(set(order)) != len(order) or set(order) != memory.keys() | risks.keys():
        raise ValueError("inconsistent ranking")
    audit = ranked["audit"]
    anchor = audit.get("anchor")
    protected = [anchor] if anchor in risks else []
    protected.extend(k for k in order if k in risks and k != anchor
                     and risks[k].get("status") == "disputed")
    limit = budget // 2 if memory else budget
    keep = set(protected[:budget])
    warnings = len(keep)
    for k in order:
        if len(keep) >= budget:
            break
        if k in keep:
            continue
        if k in risks:
            if warnings >= limit:
                continue
            warnings += 1
        keep.add(k)
    final = [k for k in order if k in keep]
    metrics = dict(input_lessons=len(memory), input_warnings=len(risks),
                   suppressed_warnings=len(risks)-warnings,
                   protected_overflow=max(0, len(protected)-budget))
    return dict(ranked, order=final, memory=[memory[k] for k in final if k in memory],
                pitfalls=[risks[k] for k in final if k in risks], balance=metrics,
                audit=dict(audit, prior_order=order, order=final, balance=metrics))
