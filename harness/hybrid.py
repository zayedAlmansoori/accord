"""Revisit an open panel. Global evidence plus independent reviewer-specific retrieval."""
from concurrent.futures import ThreadPoolExecutor
from feedback import clean,need,scope_of,similarity,vector
from dispatch import ask,enc,key
from pitfalls import lookup
from dynamic_questions import EXTRA,generate
from socratic import BANK
import secrets

def collect(log,project,q):
    failures=[v for v in lookup(log,project,q,limit=30) if v['status']=='active']
    successes=log.recall(project,q,True,limit=12)
    return failures,successes

def rank(records,task,shared,question,old):
    # Local text never enters a remote prompt. Aggregate only allowlisted facets.
    tags={**{k:v[0] for k,v in BANK.items()},**EXTRA}
    goal,issue,private=map(vector,(task,shared,question))
    scores={};links={}
    for row in records:
        terms=vector(row.get('warning',row.get('lesson','')))
        score=.2*similarity(goal,terms)+.42*similarity(issue,terms)+.38*similarity(private,terms)
        for label,words in tags.items():
            v=vector(words)
            if not v.keys() & terms.keys():continue
            fit=score+.5*similarity(issue,v)+.38*similarity(private,v)+.12*similarity(goal,v)
            scores[label]=max(scores.get(label,0),fit)
            links.setdefault(label,set()).add(row['reference'])
    # Do not force a change if nothing in the issue or question matches evidence.
    ranked=sorted(scores,key=lambda k:(-scores[k],old.index(k) if k in old else len(old),k))
    if not ranked:ranked=['assumption','evidence']
    elif not any(vector(tags[k]).keys() & (issue.keys()|private.keys()) for k in ranked):
        ranked=list(dict.fromkeys([k for k in old if k in scores]+ranked))
    return ranked,{k:sorted(v) for k,v in links.items()}

def branch(log,project,owner,proposal,opening_ticket,discovery,rerank,query=None,call=ask):
    task=clean(proposal,1200);issue=clean(discovery,1000)
    need(type(rerank)==bool,'specify rerank')
    events=log.events(opening_ticket,owner)
    need(events[0]['scope']==scope_of(project) and events[-1]['event']=='decision','need a decided open panel in this project')
    first=events[0]['body'];ctx=first['recall']
    need(first['proposal']==task and isinstance(ctx,dict) and ctx.get('mode')=='dynamic','opening mismatch')
    need(ctx.get('depth',0)<8,'start a new investigation after eight revisits')
    q=ctx.get('query',task)
    need(query is None or clean(query,1200)==q,'query mismatch')
    items=events[1]['body']['items']
    need(len(items)==2 and all(events[-1]['body'][x['id']] in ('accept','modify') for x in items),'need both opening questions')
    own={i['peer']:i['text'] for i in items}
    need(set(own)==set(ctx['pools']),'reviewer mismatch')
    previous=ctx.get('issues',[])
    issues=(previous+[issue])[-3:]
    shared=' '.join(issues)[-1000:]
    pools={};per_peer={};movement={};links={}
    failures={};successes={}
    if rerank:
        common=collect(log,project,q)
    for peer,question in own.items():
        old=ctx['pools'][peer];prior=ctx.get('peer_links',{}).get(peer,ctx['links'])
        if rerank:
            # Independent search scoped to this project plus the common task lookup.
            search=(q[:300]+' '+shared[-580:]+' '+question)[:1200]
            fresh=collect(log,project,search)
            bad={x['reference']:x for x in common[0]+fresh[0]}
            good={x['reference']:x for x in common[1]+fresh[1]}
            failures.update(bad);successes.update(good)
            pools[peer],refs=rank([*bad.values(),*good.values()],task,shared,question,old)
        else:
            pools[peer],refs=old,prior
        per_peer[peer]=refs
        for label,ids in refs.items():links[label]=sorted(set(links.get(label,[]))|set(ids))
        before=set(prior.get(old[0],[]));after=set(refs.get(pools[peer][0],[]))
        movement[peer]=dict(before=old[:3],after=pools[peer][:3],added=len(after-before),removed=len(before-after),
            focus_changed=old[0]!=pools[peer][0],context_changed=old[:3]!=pools[peer][:3])
    counts=[len(failures),len(successes)] if rerank else ctx.get('counts',[0,0])
    state=dict(mode='dynamic',query=q,pools=pools,links=links,peer_links=per_peer,counts=counts,
        parent=opening_ticket,depth=ctx.get('depth',0)+1,issues=issues,reranked=rerank,movement=movement)
    ticket=secrets.token_hex(16)
    log.open(ticket,owner,project,task,state)
    def respond(peer):
        return generate(peer,task,pools[peer],call,revisit=dict(discovery=issue,earlier_question=own[peer]))
    with ThreadPoolExecutor(2) as pool:results=dict(zip(own,pool.map(respond,own)))
    good={k:v for k,v in results.items() if 'text' in v}
    bad={k:v['error'] for k,v in results.items() if 'error' in v}
    reply=dict(ticket=ticket,owner=owner,state='partial' if bad else 'ready',mode='hybrid' if rerank else 'dynamic',
       movement=movement,matched_pitfalls=counts[0],matched_lessons=counts[1],failures=bad,advice=good,
       discovery_hash=key(enc(issue)))
    bound=log.bind(ticket,owner,reply)
    reply['suggestions']=[dict(s,source_count=len(per_peer[s['peer']].get(pools[s['peer']][0],[]))) for s in bound]
    return reply
