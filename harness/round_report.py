"""Rebuildable, content-free local report from the protected ledger."""
from collections import Counter
from contextlib import closing
from pathlib import Path
import json,os,time,secrets,math,datetime,sqlite3
from dispatch import key,enc,DATA
from feedback import scope_of
from trace_round import read,build

def summarize(log,project):
    records=[]
    issues=[]
    calls=[]
    origin={}
    with closing(sqlite3.connect(log.path)) as c:
        c.execute('BEGIN')
        for (ticket,) in c.execute('SELECT ticket FROM heads WHERE scope=?',(scope_of(project),)).fetchall():
            try:
                rows=log._read(c,ticket)
                meta=rows[0]['body'].get('recall')
                if not isinstance(meta,dict) or not meta.get('adaptive') or not meta.get('build'):continue
                side=read(log,c,rows)
                num=meta.get('round_no')
                closed=rows[-1]['event']=='complete'
                if closed:origin[key(enc(rows[-1]))]=num
                results=[x['body'] for x in side if x['event']=='measurement']
                if not num and results:num=results[0]['round_no']
                ranked=[meta['ranking']]+[x['body'] for x in side if x['event']=='refresh']
                flags=[]
                for x in rows:
                    b=x['body']
                    if x['event']=='suggestions':
                        attempts=b.get('attempts',{})
                        if len(attempts)!=2:flags.append('missing opening telemetry')
                        for peer,tr in attempts.items():
                            calls.append(dict(round=num,peer=peer,error=b.get('errors',{}).get(peer),**{k:v for k,v in tr.items() if k!='peer'}))
                    if x['event']=='review':
                        if len(b.get('replies',{}))!=2:flags.append('incomplete panel')
                        for peer,response in b['replies'].items():
                            tr=response.get('transport',{})
                            calls.append(dict(round=num,peer=peer,error=response.get('error'),**{k:v for k,v in tr.items() if k!='peer'}))
                if not closed:flags.append('open')
                if not any(x['event']=='review' for x in rows):flags.append('no review')
                if any(x.get('metrics_missing') for x in calls if x['round']==num):flags.append('transport gap')
                if not results:flags.append('no measurement')
                if len(ranked)==1:flags.append('no refresh')
                if not num:flags.append('unassigned')
                if any(not x['artifact'] for x in results):flags.append('missing digest')
                if any(x.get('error') for x in calls if x['round']==num):flags.append('provider failure')
                if rows[-1]['time']<time.time_ns()-7200*10**9 and not closed:flags.append('stale')
                choices=next((x['body'] for x in rows if x['event']=='decision'),{})
                by_peer={i['peer']:choices.get(i['id']) for x in rows if x['event']=='suggestions' for i in x['body']['items']}
                latest={m['panel']:m for m in results}
                rec=dict(round=num,build=meta['build'],start_ns=rows[0]['time'],end_ns=rows[-1]['time'],
                    state=rows[-1]['body'].get('status') if closed else rows[-1]['event'],flags=flags,decisions=by_peer,
                    steps=[dict(name=e['event'],at_ns=e['time']) for e in rows],
                    measurements=[{k:m[k] for k in ('panel','kind','verdict','metrics','used','artifact','seed')} for m in latest.values()],
                    revisions=len(results),rankings=[{k:y[k] for k in ('fixed','refreshed','order','elapsed_ms','scores','marginal','reserved')} for y in ranked])
                records.append(rec)
            except (ValueError,KeyError,IndexError,TypeError,OSError,RuntimeError) as exc:
                issues.append('unreadable entry '+key(ticket)[:10]+' '+type(exc).__name__)
    records.sort(key=lambda r:r['start_ns'])
    numbers=Counter(r['round'] for r in records if r['round'])
    if numbers:
        issues.extend('duplicate '+str(n) for n,count in numbers.items() if count>1)
        gaps=sorted(numbers)
        issues.extend('gap '+str(a+1)+' through '+str(b-1) for a,b in zip(gaps,gaps[1:]) if b>a+1)
    for r in records:
        used={ref for x in r['measurements'] for ref in x['used']}
        r['used_from_rounds']=sorted({origin[ref] for ref in used if origin.get(ref)})
        r['used_count']=len(used)
        r['retrieved_used']={method:len(used & {ref for y in r['rankings'] for ref in y[method]}) for method in ('fixed','refreshed','order')}
    summary={}
    for peer in sorted({x['peer'] for x in calls}):
        group=[x for x in calls if x['peer']==peer]
        latency=sorted(x['elapsed_ms'] for x in group if 'elapsed_ms' in x)
        costs=[x.get('usage',{}).get('usd') for x in group if isinstance(x.get('usage'),dict)]
        costs=[x for x in costs if type(x) in (int,float) and math.isfinite(x)]
        summary[peer]=dict(calls=len(group),failed=sum(bool(x['error']) for x in group),
            missing=sum('broker_ms' not in x or bool(x.get('metrics_missing')) for x in group),
            cleanup_failures=sum(bool((x.get('usage') or {}).get('cleanup_failed')) for x in group),
            p95_ms=latency[math.ceil(.95*len(latency))-1] if latency else None,
            reported_usd=round(sum(costs),6) if costs else None,cost_unknown=len(group)-len(costs))
    return dict(generated=datetime.datetime.now(datetime.timezone.utc).isoformat(),current_build=build(),issues=issues,providers=summary,rounds=records,calls=calls)

def markdown(d):
    lines=['# Accord · Longitudinal review','',d['generated']+' UTC snapshot · current build '+d['current_build'][:12],
    '', 'Only instrumented adaptive tickets are included. Diagnostic success is distinct from a promoted candidate. Compare matching panels, references and denominators only. Costs are provider estimates. Missing cost is unknown.',
    '', '## Coverage','',str(len(d['rounds']))+' tickets. '+('; '.join(d['issues']) or 'No ledger gaps detected between recorded round numbers.'),
    '', '| Advisor | Calls | Failed | Missing metrics | Cleanup failures | p95 ms | Reported USD | Unknown costs |','|---|---:|---:|---:|---:|---:|---:|---:|']
    for peer,s in d['providers'].items():lines.append('| '+' | '.join(map(str,[peer,*s.values()]))+' |')
    lines+=['','## Rounds','', '| Round | Status | Refreshes | Used | Prior sources | Flags |','|---|---|---:|---:|---|---|']
    for r in d['rounds'][::-1]:
        lines.append('| '+' | '.join(map(str,[r['round'],r['state'],len(r['rankings'])-1,r['used_count'],r['used_from_rounds'],', '.join(r['flags'])]))+' |')
    lines+=['','## Matched measurements','', '| Round | Panel | Evidence | Verdict | Errors | Stock | Words | WER |','|---|---|---|---|---:|---:|---:|---:|']
    for r in d['rounds'][::-1]:
        for m in r['measurements']:
            v=m['metrics']
            wer=round(100*v['errors']/v['words'],3) if v.get('words') and 'errors' in v else '—'
            lines.append('| '+' | '.join(map(str,[r['round'],m['panel'],m['kind'],m['verdict'],v.get('errors','—'),v.get('stock_errors','—'),v.get('words','—'),wer]))+' |')
    return '\n'.join(lines)+'\n'

def write(log,project,out):
    d=summarize(log,project)
    for name,s in [('Accord-round-three.json',enc(d)),('Accord-round-three.md',markdown(d))]:
        tmp=out/(name+'.'+secrets.token_hex(5)+'.tmp')
        tmp.write_text(s,encoding='utf8')
        os.replace(tmp,out/name)
    return dict(rounds=len(d['rounds']),issues=d['issues'])

def publish(log,project):
    config=DATA/'round-three.json'
    if not config.exists() or log.path!=DATA/'feedback.sqlite':return None
    cfg=json.loads(config.read_text(encoding='utf-8-sig'))
    if scope_of(project)!=cfg['scope']:return None
    return write(log,project,Path(cfg['directory']))

if __name__=='__main__':
    from feedback import Ledger
    project='local-'+key(str(Path.cwd().resolve()).casefold())[:24]
    print(publish(Ledger(),project))
