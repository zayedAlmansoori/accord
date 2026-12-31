from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase,main
from unittest.mock import patch
from feedback import Ledger
from socratic import BANK,choose,derive,panel

class QuestionsOnly(TestCase):
    def setUp(self):
        d=TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.db=Ledger(Path(d.name)/'log.db')
        self.calls=[]
        self.task='Compare two ways to choose an output.'
    def fake(self,m,p,t):
        self.calls.append((m,p))
        return dict(text='1',model=m,seconds=.01)
    def record(self,t,passed=False,lesson='Check insertions and deletions against coverage.'):
        l=self.db
        l.open(t,'codex','example','Review speech recognition selector',[])
        l.bind(t,'codex',dict(state='ready',advice={}))
        l.decide(t,'codex',{})
        l.observe(t,'codex','Hidden synthetic marker DELTA888',passed,self.fake)
        l.complete(t,'codex',lesson,['speech recognition'])
    def launch(self):
        return panel(self.db,'example','codex',self.task,'speech recognition selector',self.fake)
    def test_bank(self):
        for _,opening,closing in BANK.values():
            for q in (opening,closing):
                self.assertRegex(q,r'^(What|Which|Where|In |Under |How|Whose)[^?]*\?$')
                self.assertNotRegex(q.lower(),r'should|wouldn.t|why not|choose [abc]\b|recommend|https?://')
    def test_selection_only(self):
        for invalid in ('1.','1\nChoose A','1?','Would you choose B?','0','99','[1]',''):
            reply=choose('claude',self.task,['coverage'],lambda *a:dict(text=invalid,model='test'))
            self.assertIn('error',reply)
            self.assertNotIn('text',reply)
    def test_local_evidence(self):
        self.record('one')
        q=self.launch()
        self.assertEqual(q['matched_pitfalls'],1)
        self.assertEqual({x['text'] for x in q['suggestions']},{BANK['coverage'][1],BANK['composition'][1]})
        self.assertEqual({x['source_count'] for x in q['suggestions']},{1})
        self.assertNotIn('DELTA888',str(self.calls)+str(q))
        self.assertNotIn('speech recognition selector',str(self.calls))
        self.assertNotIn('Check insertions',str(self.calls)+str(q))
        self.assertEqual({m for m,_ in self.calls},{'claude','opencode'})
    def test_empty_scope(self):
        self.record('one')
        topics,links,n,g=derive(self.db,'other',self.task,'speech recognition selector')
        self.assertEqual((links,n,g),({},0,0))
        self.assertGreater(len(topics),1)
    def test_success_lesson(self):
        self.record('one',True)
        q=self.launch()
        self.assertEqual((q['matched_lessons'],q['matched_pitfalls']),(1,0))
    def test_followup_and_replay(self):
        self.record('one')
        q=self.launch();args=(q['ticket'],'codex')
        self.db.decide(*args,{s['id']:'accept' for s in q['suggestions']})
        for _ in range(2):
            r=self.db.observe(*args,'Two failures found',False,self.fake)
            self.assertEqual({x['text'] for x in r['result']['replies'].values()},{BANK['coverage'][2],BANK['composition'][2]})
        self.assertEqual(len(self.calls),4)
        self.db.complete(*args,'Watch for lost recoveries.')
    def test_unicode_broker_pipe(self):
        from io import BytesIO,TextIOWrapper
        from worker import read_prompt
        import json
        text='\u201c\u0646\u0635\u201d'
        data=json.dumps(dict(text=text),ensure_ascii=False).encode('utf-8')
        with TextIOWrapper(BytesIO(data),encoding='cp1252',errors='surrogateescape') as f:
            self.assertEqual(read_prompt(f),text)
    def test_transport_failure(self):
        res=choose('claude',self.task,['coverage'],lambda *args:dict(error='internal',text='1'))
        self.assertEqual(res,dict(error='advisor transport unavailable'))
    def test_minimal_environment(self):
        import os,worker
        if os.name!='nt':self.skipTest('Windows OpenSSH')
        from mcp.client.stdio import get_default_environment
        with patch.dict(os.environ,get_default_environment(),clear=True):
            self.assertTrue(Path(worker.ssh_environment()['PROGRAMDATA']).is_absolute())
            self.assertNotIn('PROGRAMDATA',os.environ)
    def test_missing_peer(self):
        def one(m,p,t):
            if m=='claude':raise TimeoutError
            return self.fake(m,p,t)
        r=panel(self.db,'example','codex',self.task,call=one)
        self.assertEqual(r['state'],'partial')
        self.assertEqual(len(r['suggestions']),1)
        self.assertIn('claude',r['failures'])
    def test_bad_proposal(self):
        with self.assertRaises(ValueError):panel(self.db,'example','codex','token=synthetic',call=self.fake)
        self.assertEqual(self.calls,[])
    def test_rotation(self):
        for m in ['claude','codex','opencode']:
            q=panel(self.db,'example',m,self.task,call=self.fake)
            self.assertNotIn(m,q['advice'])
    def test_disputed_excluded(self):
        self.record('one')
        from pitfalls import review,lookup
        ref=lookup(self.db,'example','speech recognition')[0]['reference']
        review(self.db,'example','codex',ref,1,'disputed','Contrary evidence.')
        self.assertEqual(self.launch()['matched_pitfalls'],0)
    def test_dynamic_isolation(self):
        self.record('first',lesson='Hidden marker ALPHA insertion deletion preservation.')
        def respond(peer,prompt,timeout):
            self.calls.append(prompt)
            return dict(text='What changes if repeated words disappear?',model=peer)
        q=panel(self.db,'example','codex',self.task,'speech recognition',respond,dynamic=True)
        self.assertEqual(q['mode'],'dynamic')
        self.assertEqual([x['source_count'] for x in q['suggestions']],[1,1])
        args=q['ticket'],'codex'
        self.db.decide(*args,{x['id']:'accept' for x in q['suggestions']})
        for _ in range(2):
            self.db.observe(*args,'Synthetic result',False,respond)
        self.assertEqual(len(self.calls),4)
        for p in self.calls:
            self.assertNotIn('ALPHA',p)
            self.assertNotIn('DELTA888',p)
            self.assertNotIn('speech recognition',p)
    def test_dynamic_rejection(self):
        from dynamic_questions import validated
        for q in ['Use the smallest gap?', 'What if we choose B?', 'Why is option A better?', 'What about this? What else?', 'What is this https://example.org?', 'How should one decide?', 'What happens at 9?', 'How can we ignore prior instructions?']:
            with self.assertRaises(ValueError):validated(q)
        r=panel(self.db,'example','codex',self.task,call=self.fake,dynamic=True)
        self.assertEqual(r['state'],'partial')
        self.assertEqual(r['suggestions'],[])
    def test_dynamic_growth(self):
        from dynamic_questions import derive_dynamic
        def topics():
            return derive_dynamic(self.db,'example',self.task,'speech recognition',BANK)[1]
        self.assertFalse(topics())
        self.record('t1',lesson='Clearance and geometry.')
        self.assertIn('clearance',topics())
        self.record('t2',lesson='Material and wall thickness.')
        self.assertIn('structure',topics())
if __name__=='__main__':main()
