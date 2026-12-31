import tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from feedback import Ledger,clean
from cycle import Cycle

class Tests(unittest.TestCase):
    def setUp(self):
        d=tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.l=Ledger(Path(d.name)/'local.sqlite')
        self.t=('unit','codex')
        self.l.open(*self.t,'example','score chain factor',[])
        self.result=dict(state='ready',advice={p:dict(model=p,text='Check streak reset') for p in ['claude','opencode']})
        self.items=self.l.bind(*self.t,self.result)
        self.choices={i['id']:'accept' for i in self.items}
        self.calls=[]
    def respond(self,peer,prompt,timeout):
        self.calls.append(peer)
        return dict(text='Check streak reset',model=peer)
    def decide(self):
        self.l.decide(*self.t,self.choices)
    def test_replay(self):
        self.decide();self.decide()
        for i in range(2):
            self.l.observe(*self.t,'passed',True,self.respond)
            self.l.complete(*self.t,'streak reset')
        self.assertCountEqual(self.calls,['claude','opencode'])
        self.assertEqual(len(self.l.events(*self.t)),7)
        self.assertFalse(self.l.recall('example','streak'))
        self.assertFalse(self.l.recall('another','streak',True))
        self.assertEqual(self.l.recall('example','streak',True)[0]['status'],'reported')
    def test_invalid(self):
        for fn,args in [(self.l.events,('unit','claude')),(self.l.complete,(*self.t,'early')),(self.l.decide,(*self.t,{})),(self.l.observe,(*self.t,'early',True))]:
            with self.assertRaises(ValueError):fn(*args)
        self.decide()
        with self.assertRaises(ValueError):self.l.decide(*self.t,dict.fromkeys(self.choices,'reject'))
    def test_verified(self):
        self.decide()
        self.l.verified(*self.t,'passed',True,{'value':2},'local',self.respond)
        self.l.complete(*self.t,'streak reset')
        self.assertEqual(self.l.recall('example','streak')[0]['status'],'verified')
    def test_interrupt(self):
        self.decide()
        self.l._observe(*self.t,'failed',False)
        with self.l.tx() as c:
            e=self.l._read(c,'unit')
            self.l._add(c,'unit',e[0]['scope'],e,'dispatch',dict(observation=3))
        with patch('feedback.time.time_ns',return_value=10**20):
            self.assertIn('error',self.l.inbox(*self.t)['result'])
        self.assertEqual(self.l.complete(*self.t,'streak reset')['status'],'failed')
        self.assertFalse(self.l.recall('example','streak',True))
    def test_budget(self):
        self.decide()
        def unavailable(*args):raise TimeoutError
        for n in range(4):
            out=self.l.observe(*self.t,str(n),False,unavailable)
            self.assertTrue(all('error' in v for v in out['result']['replies'].values()))
        with self.assertRaises(ValueError):self.l.observe(*self.t,'again',True,self.respond)
    def test_truncation(self):
        with self.l.tx() as c:c.execute('delete from log where seq=1')
        with self.assertRaises(ValueError):self.l.events(*self.t)
    def test_screen(self):
        for x in ['token=fixture','https://example.com','C:/example','/home/test','secret: fixture','a@b.com']:
            with self.assertRaises(ValueError):clean(x)
    def test_start(self):
        with patch('cycle.rpc',side_effect=[dict(state='waiting',ticket='two'),self.result]):
            out=Cycle('codex','example',self.l).start('score chain')
            self.assertEqual(len(out['suggestions']),2)
if __name__=='__main__':unittest.main()
