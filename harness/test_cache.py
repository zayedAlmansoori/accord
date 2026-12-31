import unittest,tempfile
from pathlib import Path
from context_cache import ContextCache
from procedures import Procedures
from procedure_cache import ProcedureCache

class PrefixTests(unittest.TestCase):
    def setUp(self):
        td=tempfile.TemporaryDirectory()
        self.addCleanup(td.cleanup)
        self.l=Procedures(Path(td.name)/'p.db')
        self.args=('codex','first','archive-step',['archive'],'First wording')
        self.l.correct(*self.args)
    def test_layouts(self):
        for arm in 'ABCDE':
            c=ContextCache('test','agent',arm,1)
            a=c.assemble({'a':'one','b':'two','c':'three'},['b'],'Q','H',sequence=1)
            b=c.assemble({'c':'three','b':'two','a':'one'},['b'],'R','H',sequence=1)
            self.assertEqual(a.prefix,b.prefix)
            self.assertNotEqual(a.text,b.text)
            self.assertEqual(b.reused,arm in 'CDE')
            self.assertEqual('one' in a.text,arm in 'CDE')
            self.assertEqual('two' in a.text,arm!='A')
            self.assertEqual('three' in a.text,arm=='C')
    def test_invalid(self):
        c=ContextCache('test','agent','E')
        c.assemble({},[],'T','H',sequence=3)
        for seq in (2,3):
            with self.assertRaises(ValueError):c.assemble({'a':'new'},[],'T','H',sequence=seq)
    def test_propagation(self):
        for arm in 'BCDE':
            cache=ProcedureCache(self.l,'first','claude',arm)
            self.assertIn('First wording',cache.compile('archive').text)
            v=self.l.history('first','archive-step')[0]['version']
            self.l.correct(*self.args[:-1],'Edited',expected=v)
            text=cache.compile('archive').text
            self.assertIn('Edited',text)
            self.assertNotIn('First wording',text)
            self.l.correct(*self.args,expected=v+1)
    def test_delta_and_reset(self):
        c=ProcedureCache(self.l,'first','codex','E')
        a=c.compile('archive')
        self.l.correct(*self.args[:-1],'Revised',expected=1)
        b=c.compile('archive',allow_revision_text=True)
        self.assertTrue(b.reused)
        self.assertEqual(a.prefix,b.prefix)
        self.assertIn('Revised',b.suffix)
        self.assertNotIn('First wording',c.compile('archive').text)
        self.l.correct(*self.args,retire=True,expected=2)
        self.assertNotIn('Revised',c.compile('archive',allow_revision_text=True).text)
    def test_scope(self):
        c=ProcedureCache(self.l,'other','codex','C')
        self.assertNotIn('First wording',c.compile('archive').text)
        self.assertTrue(c.compile('archive').reused)
        self.assertFalse(c.compile('archive',bypass=True).reused)
    def test_revert_shared(self):
        self.l.correct(*self.args[:-1],'Shared',shared=True)
        c=ProcedureCache(self.l,'first','codex','E')
        self.assertNotIn('Shared',c.compile('archive').text)
        self.l.correct(*self.args,expected=1,retire=True)
        b=c.compile('archive',allow_revision_text=True)
        self.assertNotIn('First wording',b.text)
        self.assertIn('Shared',b.text)
if __name__=='__main__':unittest.main()
