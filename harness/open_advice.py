"""Worker-side memory and fresh independent peers. No content template for the peers."""
import secrets
from concurrent.futures import ThreadPoolExecutor
from dispatch import ask,key
from feedback import clean,need
from hub import AGENTS
from pitfalls import lookup

def receive(call,peer,question,ticket='',phase='opening'):
    import time
    began=time.monotonic()
    data=dict(attempt=secrets.token_hex(12),phase=phase)
    from dispatch import active_call
    token=active_call.set(data)
    try:
        return _receive(call,peer,question,data)
    finally:
        active_call.reset(token)
        data['elapsed_ms']=round(1000*(time.monotonic()-began))

def _receive(call,peer,question,data):
    try:
        raw=call(peer,question,180,usage=True) if call is ask else call(peer,question,180)
        if not isinstance(raw,dict):return dict(error='invalid reply',transport=data)
        data['model']=raw.get('model')
        data['worker_seconds']=raw.get('seconds')
        data['usage']=raw.get('usage',{})
        if not raw.get('text'):
            reason=raw.get('error')
            allowed={'gateway unavailable or timed out','TimeoutExpired','CalledProcessError','RuntimeError','AssertionError','JSONDecodeError','KeyError','ValueError','provider_error','empty_answer','cleanup_failed','credential_failure','provider_timeout','invalid_response'}
            return dict(error=reason if isinstance(reason,str) and reason in allowed else ('worker_error' if reason else 'no answer'),transport=data)
        text=raw['text'].strip()
        if len(raw['text'])>=40000:return dict(error='possible broker truncation',transport=data)
        if not text:return dict(error='empty answer',transport=data)
        return dict(model=raw['model'],text=text,seconds=raw.get('seconds'),usage=raw.get('usage',{}),transport=data)
    except Exception as exc:
        return dict(error=type(exc).__name__,transport=data)

def start(log,library,project,owner,proposal,memory_query=None,task_phrases=None,with_pitfalls=True,call=ask,adaptive=False,round_no=None):
    need(owner in AGENTS,'invalid role')
    question=clean(proposal,1200)
    q=clean(memory_query or question,1200)
    if adaptive:
        from adaptive import select
        ranked=select(log,project,q,warnings=with_pitfalls)
        positive,risks=ranked['memory'],ranked['pitfalls']
    else:
        positive=log.recall(project,q,True,limit=5)
        risks=lookup(log,project,q,limit=15) if with_pitfalls else []
    procedures=library.match(project,q,task_phrases) if library else []
    ticket=secrets.token_hex(16)
    from trace_round import build
    stamp=build()
    need(round_no is None or (adaptive and 0<round_no<10000000),'round requires adaptive mode')
    peers=sorted(set(AGENTS)-{owner})
    refs=[x['reference'] for x in positive+risks]
    log.open(ticket,owner,project,question,dict(mode='open_advice',references=ranked['order'] if adaptive else refs,adaptive=adaptive,question_hash=key(question),build=stamp,round_no=round_no,query=q,warnings=with_pitfalls,ranking=ranked['audit'] if adaptive else None))
    with ThreadPoolExecutor(2) as pool:
        jobs={p:pool.submit(receive,call,p,question,ticket) for p in peers}
        answers={p:j.result() for p,j in jobs.items()}
    good={p:v for p,v in answers.items() if 'text' in v}
    bad={p:v['error'] for p,v in answers.items() if 'error' in v}
    result=dict(ticket=ticket,owner=owner,mode='open_advice',question_hash=key(question),
                build=stamp,round_no=round_no,adaptive=adaptive,attempts={p:v['transport'] for p,v in answers.items()},state='partial' if bad else 'ready',advice=good,failures=bad)
    result['suggestions']=log.bind(ticket,owner,result)
    result.update(memory=positive,pitfalls=risks,procedures=procedures)
    if adaptive:result['order']=ranked['order']
    return result

def review(call,peer,proposal,observation):
    question=proposal+'\n\n'+observation+'\n\nWhat do you make of this result?'
    return receive(call,peer,question,phase='review')
