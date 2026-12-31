import tempfile, unittest
from pathlib import Path
from unittest.mock import patch
from feedback import Ledger
from open_advice import start, lookup

class OpenAdvice(unittest.TestCase):
    def setUp(self):
        d=tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.log=Ledger(Path(d.name)/'log')
        self.args=(self.log,None,'example','codex')
        self.question='How could we improve recognition?'

    def test_isolation(self):
        calls=[]
        def fake(peer,prompt,timeout):
            calls.append((peer,prompt))
            return dict(text=peer+'x'*2500,model=peer)
        with patch('open_advice.lookup',return_value=[dict(reference='x',warning='private-canary')]):
            r=start(*self.args,self.question,'private retrieval',call=fake)
        self.assertEqual(r['pitfalls'][0]['warning'],'private-canary')
        self.assertEqual([p for m,p in calls],[self.question]*2)
        self.assertEqual(len(set(m for m,p in calls)),2)
        self.assertEqual(len(r['suggestions']),2)
        for i in r['suggestions']:
            self.assertEqual(i['text'],i['peer']+'x'*2500)
        t=r['ticket']
        self.log.decide(t,'codex',{i['id']:'accept' for i in r['suggestions']})
        summary='The tested approach failed.'
        for _ in range(2):
            self.log.observe(t,'codex',summary,False,call=fake)
        self.assertEqual([p for m,p in calls[2:]],[self.question+'\n\n'+summary+'\n\nWhat do you make of this result?']*2)
        self.log.complete(t,'codex','Check recognition changes on fresh samples.',['speech recognition selector'])
        self.assertTrue(lookup(self.log,self.args[2],'speech recognition selector'))

    def test_partial(self):
        def fake(peer,prompt,timeout):
            return dict(text='x'*(40000 if peer=='claude' else 50),model=peer)
        r=start(*self.args,self.question,call=fake)
        self.assertEqual(r['state'],'partial')
        self.assertEqual(len(r['suggestions']),1)
        with self.assertRaises(ValueError):
            start(*self.args,'https://example.org',call=fake)
