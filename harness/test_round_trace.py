import os,asyncio,json,sys,tempfile,unittest,sqlite3
from unittest.mock import patch
from contextlib import closing
from pathlib import Path
from dispatch import key,enc
from feedback import Ledger
from open_advice import start,receive
from trace_round import checkpoint,append
from round_report import summarize,write
from check import request,ClientSession,StdioServerParameters,stdio_client

def fake(peer,text,timeout,**kwargs):
    if peer=='opencode':return {'error':'provider_timeout'}
    return dict(text='fixture-content',model='fixture',usage={'usd':.012})

class Traces(unittest.TestCase):
    def setUp(self):
        folder=tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder=Path(folder.name)
        self.log=Ledger(self.folder/'feedback.sqlite')
    def test_recovery(self):
        log=self.log
        q=start(log,None,'demo','codex','test replay',adaptive=True,call=fake,round_no=3)
        self.assertEqual(q['failures'],{'opencode':'provider_timeout'})
        t=q['ticket']
        log.decide(t,'codex',{i['id']:'accept' for i in q['suggestions']})
        seq=log._observe(t,'codex','test outcome',False)
        with log.tx() as c:
            r=log._read(c,t)
            log._add(c,t,r[0]['scope'],r,'dispatch',dict(observation=seq))
        now=r[-1]['time']
        with patch('feedback.time.time_ns',return_value=now+150*10**9):
            self.assertEqual(log.inbox(t,'codex')['state'],'dispatch')
        with patch('feedback.time.time_ns',return_value=now+220*10**9):
            self.assertEqual(log.inbox(t,'codex')['state'],'review')
        d=summarize(log,'demo')
        self.assertIn('incomplete panel',d['rounds'][0]['flags'])
        self.assertIn('no measurement',d['rounds'][0]['flags'])
        self.assertNotIn('fixture-content',enc(d))
        self.assertFalse(summarize(log,'other')['rounds'])
        self.assertEqual(receive(lambda *_:dict(error='private-exception'),'claude','safe')['error'],'worker_error')

    def test_balanced(self):
        from adaptive import select
        from unittest.mock import Mock
        db=Mock()
        db.recall.return_value=[dict(reference='lesson'+str(i),lesson='preventing omissions',status='reported') for i in range(4)]
        risks=[dict(reference=str(i),warning='packet replay omission '+str(100+i),age_days=0,status='active') for i in range(28)]
        with patch('adaptive.lookup',return_value=risks):
            x=select(db,'demo','packet replay omission')
            self.assertGreaterEqual(len(x['memory']),2)
            self.assertLessEqual(len(x['order']),20)
            self.assertTrue(set(x['audit']['reserved'])<=set(x['order']))
            self.assertEqual(len(select(db,'demo','x'*1200,'y'*550,warnings=False)['pitfalls']),0)

    def test_validation(self):
        log=self.log
        t=start(log,None,'demo','codex','test replay',adaptive=True,call=fake,round_no=4)['ticket']
        def put(**args):
            d=dict(round_no=4,panel='fixture',kind='reused',verdict='rejected',metrics={'words':10,'errors':3},reason='sanitized note',used=[],artifact='a'*64,seed=1)
            return checkpoint(log,'demo','codex',t,**{**d,**args})
        for kw in [dict(used=['x']),dict(metrics={'words':0}),dict(metrics={'x':float('inf')}),dict(round_no=3),dict(metrics=dict(errors=1,substitutions=2,insertions=0,deletions=0)),dict(artifact='abc')]:
            with self.assertRaises(ValueError):put(**kw)
        self.assertEqual(put(),put())
        self.assertEqual(put(metrics={'words':10,'errors':2})['revision'],2)
        with self.assertRaises(ValueError):append(log,'other','codex',t,'refresh',{})
        write(log,'demo',self.folder)
        self.assertIn('20.0',(self.folder/'Accord-round-three.md').read_text(encoding='utf8'))
        with log.tx() as c:c.execute('DELETE FROM log WHERE ticket=? AND seq=1',(t,))
        self.assertTrue(summarize(log,'demo')['issues'])

    def test_mcp_restart(self):
        asyncio.run(self.replay())
    async def replay(self):
        home=Path(__file__).resolve().parent
        boot="""import sys,os,runpy
sys.path.insert(0,sys.argv[1])
os.environ['ACCORD_STUDY_DIR']=os.getcwd()
import dispatch,subprocess
def mock(argv,**kw):
    v=dispatch.json.loads(kw['input'])
    assert 'private-canary' not in v['prompt']['text']
    from test_round_trace import fake
    d=fake(v['config']['argv'][-2],'',180)
    return subprocess.CompletedProcess(argv,0,dispatch.enc(d).encode())
import hub
dispatch.DATA=dispatch.Path.cwd()
dispatch.read=lambda p:dict(python=sys.executable,broker='stub')
real=subprocess.run
def run(args,*a,**kw):
    if args==['stub']:return mock(args,**kw)
    return real(args,*a,**kw)
subprocess.run=run
sys.argv=['bridge.py','codex']
runpy.run_module('bridge',run_name='__main__')
"""
        from dispatch import DATA
        params=StdioServerParameters(command=sys.executable,env={'ACCORD_HUB_DATA':str(DATA)},args=['-B','-c',boot,str(home)],cwd=str(self.folder))
        for index in range(2):
            async with stdio_client(params) as streams,ClientSession(*streams) as s:
                await s.initialize()
                if index==0:
                    q=await request(s,'standup',proposal='How can a device reconnect?',memory_query='private-canary privacy network',round_no=7)
                    self.assertTrue(q['adaptive'])
                    self.assertEqual(q['state'],'partial')
                    t=q['ticket']
                    await request(s,'decide',ticket=t,choices={x['id']:'accept' for x in q['suggestions']})
                    await request(s,'refresh_lessons',ticket=t,discovery='private-canary timeout')
                else:
                    await request(s,'round_result',ticket=t,round_no=7,panel='connection',kind='diagnostic',verdict='diagnostic',metrics={'checks':2},reason='fixture observed',used=[],artifact='b'*64)
                    for _ in range(2):
                        await request(s,'observe',ticket=t,summary='A timeout occurred.',passed=False)
                    await request(s,'complete',ticket=t,lesson='Track connection timeouts separately.')
                    old=await request(s,'standup',proposal='Check timeouts',adaptive=False)
                    self.assertFalse(old['adaptive'])
        log=Ledger(self.folder/'study.sqlite')
        project='local-'+key(str(self.folder.resolve()).casefold() if os.name=='nt' else str(self.folder.resolve()))[:24]
        d=summarize(log,project)
        self.assertEqual(d['issues'],[])
        self.assertEqual(len(d['rounds']),1)
        self.assertEqual(len(d['calls']),3)
        self.assertEqual(d['providers']['claude']['reported_usd'],.024)
        self.assertNotIn('private-canary',enc(d))
        self.assertEqual(len(d['rounds'][0]['rankings']),2)
        with closing(sqlite3.connect(self.folder/'transport.sqlite')) as c:
            ids={r[0] for r in c.execute('SELECT attempt FROM links')}
            self.assertTrue(all(a['attempt'] in ids for a in d['calls']))
