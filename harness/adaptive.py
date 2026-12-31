"""Adaptive local retrieval. Preserve project boundaries, trigger checks and dispute notes."""
from feedback import clean, vector, similarity
from pitfalls import lookup

def select(log, project, query, discovery='', warnings=True, budget=20):
    query=clean(query,1200)
    discovery=clean(discovery,550) if discovery else ''
    combined=(query[:1200-len(discovery)-1]+' '+discovery).strip() if discovery else query
    import time
    began=time.perf_counter()
    pool={}
    shadows={}
    for text in dict.fromkeys([query,combined,discovery]):
        if not text:continue
        hits=list(log.recall(project,text,True,limit=30))
        if warnings:hits+=lookup(log,project,text,limit=30)
        shadows[text]=[x['reference'] for x in hits if 'lesson' in x][:5]+[x['reference'] for x in hits if 'warning' in x][:15]
        for item in hits:pool[item['reference']]=item
    focus=vector(discovery or query)
    origin=vector(query)
    candidates=[]
    for ref,item in pool.items():
        terms=vector(item.get('warning') or item['lesson'])
        status=item.get('status')
        age=item.get('age_days')
        score=.64*similarity(terms,focus)+.36*similarity(terms,origin)
        score+=.09*(status=='verified')+.04*(status=='disputed')
        if age is not None:score+=.05/(1+age/14)
        if status=='needs recheck':score-=.07
        candidates.append((score,ref,terms))
    initial={k:round(score,6) for score,k,_ in candidates}
    chosen=[]
    adjusted={}
    # Keep one genuinely matching triggered warning even when its body uses different vocabulary.
    anchor=next((ref for ref,i in pool.items() if 'warning' in i and i.get('status')=='active'),None)
    # Reserve up to two matches of each kind without forcing a fixed ratio.
    reserved=set()
    for field in ('lesson','warning'):
        eligible=[row for row in candidates if field in pool[row[1]]]
        reserved.update(row[1] for row in sorted(eligible,key=lambda r:r[0],reverse=True)[:min(2,budget//2)])
    required=sorted(reserved)
    while candidates and len(chosen)<budget:
        def marginal(row):
            return row[0]-.24*max((similarity(row[2],v[2]) for v in chosen),default=0)
        eligible=candidates if budget-len(chosen)>len(reserved) else [r for r in candidates if r[1] in reserved]
        best=max(eligible,key=lambda row:(marginal(row),row[1]))
        candidates.remove(best)
        adjusted[best[1]]=round(marginal(best),6)
        if best[1] not in reserved and best[1]!=anchor and marginal(best)<.045 and pool[best[1]].get('status')!='disputed':continue
        reserved.discard(best[1])
        chosen.append(best)
    ranked=[pool[k] for _,k,_ in chosen]
    return dict(memory=[x for x in ranked if 'lesson' in x],
                pitfalls=[x for x in ranked if 'warning' in x],
                order=[k for _,k,_ in chosen],candidates=len(pool),
                audit=dict(fixed=shadows[query],refreshed=shadows[combined],scores=initial,reserved=required,
                           marginal=adjusted,anchor=anchor,order=[k for _,k,_ in chosen],
                           elapsed_ms=round(1000*(time.perf_counter()-began),2)))
