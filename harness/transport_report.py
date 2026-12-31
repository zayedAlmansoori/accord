"""Local bridge call summary. No prompt or response content."""
from collections import Counter,defaultdict
from contextlib import closing
import json,math,sqlite3
from dispatch import DATA

def report():
    groups=defaultdict(list)
    db=DATA/'transport.sqlite'
    if not db.exists():return {}
    with closing(sqlite3.connect(db.as_uri()+'?mode=ro',uri=True)) as c:
        for row in c.execute("SELECT peer,status,elapsed_ms,sent,received FROM calls WHERE at>=unixepoch()-86400"):
            groups[row[0]].append(row)
    result={}
    for peer,rows in groups.items():
        latency=sorted(r[2] for r in rows)
        def pct(q):return latency[math.ceil(len(rows)*q)-1]
        result[peer]=dict(calls=len(rows),outcomes=Counter(r[1] for r in rows),p50_ms=pct(.5),p95_ms=pct(.95),
                          sent_bytes=sum(r[3] for r in rows),received_bytes=sum(r[4] for r in rows))
    return result

if __name__=='__main__':print(json.dumps(report(),indent=2))
