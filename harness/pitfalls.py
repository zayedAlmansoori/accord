"""Advisory failure records backed by the existing sealed event ledger."""
import time,re
from feedback import clean,need,key,enc,vector,similarity,scope_of
from procedures import words

DAY=86400*10**9
def bucket(scope):return key('warnings-v1/'+scope)
def pointer(scope,reference):return key('failure/'+scope+'/'+reference)
def statements(text):
    return ' '.join(re.findall(r'\w+',text.casefold()))
def learn(log,c,events,*,triggers=None,warning=None,evidence=None):
    """Must run in the same transaction as the source. Historical imports use this too."""
    first,last=events[0],events[-1]
    need(last['event']=='complete' and last['body']['status']=='failed','only closed failures')
    owner=first['body']['owner'];scope=first['scope']
    ref=key(enc(last));t=pointer(scope,ref)
    prior=log._read(c,t,owner)
    if prior:return ref
    body=last['body']
    tags=sorted(set(clean(x,90).casefold() for x in (triggers or [])))
    need(len(tags)<=16 and all(2<=len(words(x))<=8 for x in tags),'use distinctive multiword triggers')
    risk=clean(warning or body['lesson'],600)
    summary=clean(evidence or body['evidence'],800)
    record=dict(owner=owner,source=first['ticket'],reference=ref,warning=risk,evidence=summary,
                triggers=tags,source_time=last['time'],status='active',receipt=bool(body['receipt']),
                origin='reviewed import' if warning else 'failed outcome',counterexample=None)
    log._add(c,t,bucket(scope),prior,'warning',record)
    return ref
def review(log,project,owner,reference,revision,status,reason):
    need(status in ('active','disputed','retired'),'invalid disposition')
    need(re.fullmatch('[0-9a-f]{64}',reference),'invalid reference')
    scope=scope_of(project);t=pointer(scope,reference)
    with log.tx() as c:
        rows=log._read(c,t,owner)
        need(rows and len(rows)==revision,'missing or changed warning')
        log._add(c,t,bucket(scope),rows,'review-warning',dict(status=status,reason=clean(reason,300)))
        return dict(status=status,revision=len(rows))
def lookup(log,project,query,*,limit=5,references=None,include_inactive=False):
    scope=scope_of(project)
    q=clean(query,1200);terms=words(q);v=vector(q)
    if references is not None:
        need(len(references)<=50 and all(re.fullmatch('[0-9a-f]{64}',x) for x in references),'invalid references')
    need(1<=limit<=30,'invalid limit')
    hits={}
    with log.tx() as c:
        tickets=[t for t, in c.execute('SELECT ticket FROM heads WHERE scope=?',(bucket(scope),))]
        for t in tickets:
            events=log._read(c,t)
            item=events[0]['body'];ref=item['reference']
            if references is not None and ref not in references:continue
            status=events[-1]['body']['status']
            if status=='retired' and not include_inactive:continue
            src=log._read(c,item['source'],item['owner'])
            need(src and src[0]['scope']==scope and src[-1]['body'].get('status')=='failed' and key(enc(src[-1]))==ref,'failure source mismatch')
            brief=src[0]['body']['proposal']
            text=brief+' '+item['warning']
            score=similarity(v,vector(text))
            if references is None:
                if item['triggers']:
                    if not any(words(x)<=terms for x in item['triggers']):continue
                elif len(set(v)&set(vector(text)))<2 or score<.18:continue
            age=max(0,(time.time_ns()-events[-1]['time'])//DAY)
            if age>=90 and status=='active':status='needs recheck'
            entry=dict(reference=ref,revision=len(events),warning=item['warning'],evidence=item['evidence'],
                status=status,origin=item['origin'],source_role=item['owner'],verified_test=item['receipt'],
                advisory_only=True,review=events[-1]['body'].get('reason'),age_days=age)
            # Copies of one claim never earn extra votes. A conflicting review travels with it.
            claim=statements(item['warning']) or ref
            rank=(int(status=='disputed'),score,events[-1]['time'])
            if claim not in hits or hits[claim][0]<rank:hits[claim]=(rank,entry)
    return [x[1] for x in sorted(hits.values(),key=lambda p:p[0],reverse=True)[:limit]]
