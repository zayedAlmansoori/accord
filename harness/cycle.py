"""Trusted task runner. The harness owns dispatch, grading and closeout."""
from feedback import Ledger,need,clean
from hub import rpc,LIMIT
from dispatch import ask
import time
from pitfalls import lookup

class Cycle:
    def __init__(self,owner,project,ledger=None,library=None):
        self.owner=owner
        self.project=project
        self.log=ledger or Ledger()
        self.library=library
    def submit(self,proposal,task_phrases=None,with_pitfalls=True):
        try:clean(proposal,1200)
        except ValueError:return dict(state='rejected',error='use a short sanitized proposal')
        memories=self.log.recall(self.project,proposal,True)
        procedures=self.library.match(self.project,proposal,task_phrases) if self.library else []
        warnings=lookup(self.log,self.project,proposal) if with_pitfalls else []
        q=rpc(self.owner,'submit',proposal=proposal)
        q['procedures']=procedures
        q['pitfalls']=warnings
        if q.get('ticket'):
            self.log.open(q['ticket'],self.owner,self.project,proposal,memories)
            q['memory']=memories
        return q
    def poll(self,t):
        response=rpc(self.owner,'poll',ticket=t)
        if response.get('state') in ('ready','timeout','partial'):
            try:response['suggestions']=self.log.bind(t,self.owner,response)
            except ValueError as e:
                if str(e)!='unknown ticket':raise
                response['legacy']=True
        return response
    def start(self,proposal,task_phrases=None,with_pitfalls=True):
        q=self.submit(proposal,task_phrases,with_pitfalls)
        if not q.get('ticket'):return q
        end=time.monotonic()+LIMIT+1
        while q['state']=='waiting' and time.monotonic()<end:
            time.sleep(.45)
            result=self.poll(q['ticket'])
            if 'error' in result:return result
            q.update(result)
        return q
    def run(self,proposal,work,verify,lesson,max_attempts=2):
        """work returns decisions and an artifact. verify is a trusted host callback."""
        need(1<=max_attempts<=4,'invalid attempt budget')
        panel=self.start(proposal)
        need('suggestions' in panel,'missing consultation')
        ticket=panel['ticket']
        feedback=None
        for idx in range(max_attempts):
            decisions,artifact=work(panel,feedback,idx)
            if idx==0:self.log.decide(ticket,self.owner,decisions)
            passed,summary,material,verifier=verify(artifact,idx)
            review=self.log.verified(ticket,self.owner,summary,passed,material,verifier)
            feedback=dict(observation=summary,review=review['result'])
            if passed:break
        outcome=self.log.complete(ticket,self.owner,lesson)
        return ticket,outcome
