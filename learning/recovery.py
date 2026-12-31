"""Bounded recovery for trusted, read-only single-turn inference records."""
import hashlib


def plan(row, *, read_only=False, attempt=0, context=262144):
    if (read_only is not True or attempt != 0 or row.get("ok") is not False or
            row.get("fallback") is not False or row.get("context_ok") is not True or
            row.get("telemetry_error") or row.get("timed_out") or row.get("contention")):
        return None
    cap, count = row.get("max_tokens"), row.get("token_estimate")
    if not all(type(x) is int and x > 0 for x in (cap, count, context)):
        return None
    before, after = row.get("before"), row.get("after")
    if not isinstance(before, dict):
        return None
    if (row.get("error") == "busy" and row.get("attempted") is False
            and row.get("dispatch_state") in ("pending_or_interrupted", "not_sent")
            and row.get("actual_route") is None and row.get("dispatch_count") is None
            and row.get("request_delta") is None and row.get("finish") is None
            and type(before.get("jobs")) is int and before["jobs"] > 0):
        grant = cap
    elif (row.get("attempted") is True and row.get("finish") == "length"
          and row.get("error") in ("ValueError", "length") and row.get("truncated") is True
          and row.get("actual_route") == "native" and row.get("native_ack") is True
          and row.get("dispatch_state") == "sent" and row.get("contention") is False
          and row.get("request_delta") == row.get("dispatch_count") == 1
          and row.get("route_delta") == [0, 1] and isinstance(after, dict)
          and before.get("pid") is not None and before["pid"] == after.get("pid")
          and before.get("jobs") == after.get("jobs") == 0):
        grant = min(2*cap, 4096)
        if grant <= cap:
            return None
    else:
        return None
    if grant > 4096 or grant + count + 16 > context:
        return None
    return dict(grant=grant, delay_seconds=2, attempt=1)


def recover(row, prompt, digest, send, sleep, **limits):
    """Caller owns durable attempt reservation and an independently validating sender."""
    action = plan(row, **limits)
    if not action or hashlib.sha256(prompt).hexdigest() != digest:
        return dict(status="hold")
    sleep(action["delay_seconds"])
    reply = send(prompt, action["grant"])
    valid = (reply.get("ok") is True and reply.get("validation") is True and
             reply.get("finish") == "stop" and reply.get("truncated") is False)
    return dict(status="verified" if valid else "failed", action=action, reply=reply)
