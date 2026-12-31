from unittest import TestCase
from tempfile import TemporaryDirectory
from pathlib import Path
import json
from feedback import Ledger
from socratic import panel
from hybrid import branch

class Branching(TestCase):
    def setUp(self):
        d=TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.db=Ledger(Path(d.name)/'log')
        self.calls=[]
        self.task='Compare route costs with different tolls for harbor dispatch.'
        self.seed('one','Route costs and fuel distance dominated. MARKER.')
        self.seed('two','Closure windows and reopening delay affected dispatch.')
        self.seed('three','Ferry departure interval and transfer schedules.')
        q=panel(self.db,'demo','codex',self.task,'harbor dispatch',self.fake,dynamic=True)
        self.args=(self.db,'demo','codex',self.task,q['ticket'],'A ferry departure was missed during a closure.')
        self.db.decide(q['ticket'],'codex',{i['id']:'accept' for i in q['suggestions']})
    def seed(self,t,lesson):
        l=self.db
        l.open(t,'codex','demo',self.task,[])
        l.bind(t,'codex',dict(state='ready',advice={}))
        l.decide(t,'codex',{})
        l.observe(t,'codex','Synthetic test',False)
        l.complete(t,'codex',lesson,['harbor dispatch'])
    def fake(self,peer,prompt,timeout):
        data=json.loads(prompt.split('\n')[-1])
        self.calls.append((peer,data))
        return dict(text='What if the ferry departure interval changes?' if peer=='claude' else 'When does the closure require reopening?',model=peer)
    def test_paired(self):
        a,b=[branch(*self.args,k,call=self.fake) for k in (False,True)]
        self.assertEqual(a['discovery_hash'],b['discovery_hash'])
        self.assertFalse(any(x['context_changed'] for x in a['movement'].values()))
        self.assertTrue(any(x['context_changed'] for x in b['movement'].values()))
        for peer in b['movement']:
            x,y=[v for p,v in self.calls if p==peer and 'revisit' in v]
            self.assertEqual(x['revisit'],y['revisit'])
            self.assertEqual(x['task'],y['task'])
        self.assertNotEqual(*[m['after'][0] for m in b['movement'].values()])
        self.assertNotIn('MARKER',str(self.calls))
        self.assertEqual(len(self.calls),6)
    def test_boundaries(self):
        for i,v in [(1,'other'),(2,'claude'),(3,'Different task'),(5,'token=private')]:
            a=list(self.args);a[i]=v
            with self.assertRaises(ValueError):branch(*a,True,call=self.fake)
        self.assertEqual(len(self.calls),2)
    def test_new_sources(self):
        self.seed('four','Late handling causes late deadlines.')
        a,b=[branch(*self.args,k,call=self.fake) for k in (False,True)]
        self.assertGreater(b['matched_pitfalls'],a['matched_pitfalls'])
    def test_close_and_repeat(self):
        c=branch(*self.args,True,call=self.fake)
        t=c['ticket']
        self.db.decide(t,'codex',{x['id']:'accept' for x in c['suggestions']})
        child=branch(*self.args[:4],t,'Now unloading takes longer.',True,call=self.fake)
        self.assertEqual(self.db.events(child['ticket'],'codex')[0]['body']['recall']['depth'],2)
        for _ in range(2):self.db.observe(t,'codex','Fit measured',True,self.fake)
        self.assertEqual(len(self.calls),8)
        with self.assertRaises(ValueError):branch(*self.args[:4],t,'Again',True,call=self.fake)
