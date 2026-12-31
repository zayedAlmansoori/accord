"""Private experiment traces. Local sealed side journals never enter peer prompts."""
import math,re,time
from pathlib import Path
from functools import lru_cache
from dispatch import enc,key
from feedback import need,scope_of,clean

@lru_cache(maxsize=1)
def build():
    files=('bridge','adaptive','dispatch','open_advice','feedback','worker','trace_round','pitfalls','hub','round_report')
    return key(enc({name:key(Path(__file__).with_name(name+'.py').read_text(encoding='utf-8-sig')) for name in files}))

def trace_id(ticket):
    return key('observations-v1/'+ticket)

def append(log,project,owner,ticket,kind,data):
    scope=scope_of(project)
    with log.tx() as c:
        events=log._read(c,ticket,owner)
        need(events and events[0]['scope']==scope,'unknown scoped ticket')
        mode=events[0]['body'].get('recall')
        need(isinstance(mode,dict) and mode.get('adaptive'),'adaptive ticket required')
        side=trace_id(ticket)
        rows=log._read(c,side,owner)
        payload=dict(owner=owner,source=ticket,source_seq=len(events)-1,source_hash=key(enc(events[-1])),**data)
        if not rows or rows[-1]['event']!=kind or rows[-1]['body']!=payload:
            log._add(c,side,key('observations/'+scope),rows,kind,payload)
        return dict(saved=True,revision=len(rows))

def read(log,c,events):
    rows=log._read(c,trace_id(events[0]['ticket']),events[0]['body']['owner'])
    for row in rows:
        x=row['body']
        need(x['source']==events[0]['ticket'] and x['source_hash']==key(enc(events[x['source_seq']])),'trace source mismatch')
    return rows

def checkpoint(log,project,owner,ticket,round_no,panel,kind,verdict,metrics,reason,used,artifact,seed):
    need(0<round_no<10000000,'invalid round')
    need(re.fullmatch('[a-z][a-z0-9_-]{1,48}',panel),'generic panel slug required')
    need(kind in ('diagnostic','reused','fresh','control','infrastructure'),'invalid evidence type')
    need(verdict in ('accepted','rejected','inconclusive','blocked','diagnostic'),'invalid verdict')
    need(not artifact or re.fullmatch('[0-9a-f]{64}',artifact),'expected SHA256')
    need(len(metrics)<=100 and all(re.fullmatch('[a-z][a-z0-9_]{0,47}',k) and type(v) in (float,int) and math.isfinite(v) for k,v in metrics.items()),'invalid numeric measurement')
    for k in ('words','errors','stock_errors','insertions','deletions','substitutions','clips'):
        if k in metrics:need(metrics[k]>=0 and int(metrics[k])==metrics[k],'invalid count')
    if 'words' in metrics:need(metrics['words']>0,'empty denominator')
    if all(x in metrics for x in ('errors','insertions','deletions','substitutions')):
        need(metrics['errors']==metrics['insertions']+metrics['deletions']+metrics['substitutions'],'error count mismatch')
    with log.tx() as c:
        e=log._read(c,ticket,owner)
        need(e and e[0]['scope']==scope_of(project),'unknown scoped ticket')
        meta=e[0]['body']['recall']
        need(isinstance(meta,dict) and meta.get('adaptive') and meta.get('round_no') in (None,round_no),'wrong round')
        references=set(meta['references'])
        for row in read(log,c,e):
            if row['event']=='refresh':references.update(row['body']['order'])
        need(set(used)<=references,'unseen lesson')
    return append(log,project,owner,ticket,'measurement',dict(round_no=round_no,panel=panel,kind=kind,verdict=verdict,metrics=metrics,reason=clean(reason,600),used=sorted(set(used)),artifact=artifact,seed=seed))
