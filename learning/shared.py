"""Local consultation shadow. Only counts and allowlisted role labels leave this function."""
from .balance import balance


def inspect_session(events, resolve):
    first = events[0]
    if first["event"] != "proposal":
        return None
    scope, ticket = first["scope"], first["ticket"]
    if not scope or not ticket or any(e["scope"] != scope or e["ticket"] != ticket for e in events):
        raise ValueError("mixed session")
    owner = first["body"]["owner"]
    peers = {"codex", "claude", "opencode"}
    if owner not in peers:
        raise ValueError("unsupported owner")
    peers.remove(owner)
    mode = first["body"].get("recall")
    if not isinstance(mode, dict) or mode.get("mode") != "open_advice":
        return dict(owner=owner, coverage="unsupported")
    if mode.get("round_no") is not None:
        return None  # numbered trials have their own observer
    refs = mode["references"]
    if not isinstance(refs, list) or len(refs) > 64 or len(set(refs)) != len(refs):
        raise ValueError("invalid reference list")
    responses, reviewed = set(), set()
    for event in events:
        body = event["body"]
        if event["event"] == "suggestions":
            responses.update(x["peer"] for x in body["items"] if x["peer"] in peers)
        if event["event"] == "review":
            reviewed = {k for k, v in body["replies"].items()
                        if k in peers and v.get("text") and not v.get("error")}
    record = dict(owner=owner, coverage="unknown", replies=sorted(responses),
                  reviewed=sorted(reviewed), closed=events[-1]["event"] == "complete",
                  exposed=len(refs), effect="unknown")
    ranking = mode.get("ranking") or {}
    if ranking and ranking["order"] != refs:
        raise ValueError("ranking mismatch")
    memory, warnings = [], []
    for ref in refs:
        role = resolve(scope, ref, first["time"])
        if role == "lesson":
            memory.append(dict(reference=ref))
        elif role in ("active", "disputed", "needs recheck"):
            warnings.append(dict(reference=ref, status=role))
        else:
            return record
    candidate = balance(dict(order=refs, memory=memory, pitfalls=warnings, audit=ranking))
    return dict(record, coverage="ranked" if ranking else "legacy", **candidate["balance"])
