import tempfile,unittest
from pathlib import Path
from procedures import Procedures
from unittest.mock import patch
from feedback import Ledger
from cycle import Cycle

class TestProcedures(unittest.TestCase):
    def setUp(self):
        d=tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.path=Path(d.name)/'steps.db'
        self.p=Procedures(self.path)
        self.args=('codex','first','archive-metadata',['publish archive'],'Remove geographic identifiers')
    def test_scopes(self):
        self.p.correct(*self.args)
        self.assertFalse(self.p.match('other','publish archives'))
        self.p.correct(*self.args,shared=True)
        self.assertEqual(len(self.p.match('other','publish archives')),1)
        self.assertEqual(len(self.p.match('first','publish archives')),1)
        self.assertFalse(self.p.match('first','archive only'))
        self.assertEqual(self.p.catalog('first'),['archive-metadata'])
    def test_revise(self):
        self.p.correct(*self.args)
        self.assertEqual(self.p.correct(*self.args)['version'],1)
        with self.assertRaises(ValueError):self.p.correct(*self.args[:-1],'new')
        self.p.correct(*self.args[:-1],'new',expected=1)
        self.assertEqual(self.p.match('first','publish archive')[0]['step'],'new')
        self.p.correct(*self.args,expected=2,retire=True)
        self.assertFalse(self.p.match('first','publish archive',names=['archive-metadata']))
        self.assertFalse(self.p.catalog('first'))
        self.assertEqual(len(self.p.history('first','archive-metadata')),3)
        self.p.correct(*self.args,expected=3)
        self.assertEqual(self.p.history('first','archive-metadata')[0]['version'],4)
    def test_trigger_and_role(self):
        for v in ['token=example','C:/example','https://example.com','']:
            with self.assertRaises(ValueError):self.p.correct(*self.args[:-1],v)
        with self.assertRaises(ValueError):self.p.correct('bogus',*self.args[1:])
        self.assertFalse(self.p.catalog('first'))
    def test_persistence(self):
        self.p.correct(*self.args,shared=True)
        self.assertNotIn(b'geographic',self.path.read_bytes())
        self.assertEqual(Procedures(self.path).match('other','package zip',['publish archive'])[0]['role'],'codex')
        self.assertEqual(Procedures(self.path).match('other','package zip',names=['archive-metadata'])[0]['role'],'codex')
    def test_prompt_hint(self):
        from turn import hints
        import json
        self.p.correct('codex','first','puzzle-scorecard-sort',['sort puzzle scorecards'],'Custom order',True)
        for prompt in ['private puzzle scorecard','format scorecard','read groceries']:
            self.assertEqual(hints(json.dumps(dict(prompt=prompt)),self.path,'other'),[])
        self.assertEqual(hints(json.dumps(dict(prompt='format a puzzle scorecard')),self.path,'other')[0]['step'],'Custom order')
    def test_local_only(self):
        self.p.correct(*self.args)
        with patch('cycle.rpc',return_value=dict(state='waiting',ticket='id')) as rpc:
            result=Cycle('claude','first',Ledger(self.path.with_suffix('.log')),self.p).submit('publish archive')
            self.assertEqual(len(result['procedures']),1)
            rpc.assert_called_once_with('claude','submit',proposal='publish archive')
    def test_conflict_priority(self):
        self.p.correct(*self.args,shared=True)
        self.p.correct('claude',*self.args[1:-1],'local check')
        self.assertEqual(self.p.match('first','publish archive')[0]['step'],'local check')
        self.assertNotEqual(self.p.match('other','publish archive')[0]['step'],'local check')
if __name__=='__main__':unittest.main()
