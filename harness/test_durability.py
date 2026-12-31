"""Crash simulation and real local process transport. No credentials or provider calls."""
import os,sys,tempfile,subprocess,unittest,sqlite3
from pathlib import Path
from contextlib import closing
from feedback import Ledger
from dispatch import key,enc
from round_report import summarize
from open_advice import start
from trace_round import checkpoint
class Durability(unittest.TestCase):
    def test_uncommitted_crash(self):
        with tempfile.TemporaryDirectory() as name:
            path=Path(name)/'log'
            db=Ledger(path)
            ticket=start(db,None,'pilot','codex','How to recover?',adaptive=True,round_no=3,
                         call=lambda *a:dict(model='local',text='test'))['ticket']
            before=db.events(ticket,'codex')
            # Simulate interruption between modifying the chain and committing its new head.
            cmd="""import os,sqlite3,sys
c=sqlite3.connect(sys.argv[1])
c.execute('BEGIN IMMEDIATE')
c.execute('DELETE FROM log')
os._exit(23)
"""
            self.assertEqual(subprocess.run([sys.executable,'-B','-c',cmd,str(path)]).returncode,23)
            self.assertEqual(before,Ledger(path).events(ticket,'codex'))
            self.assertEqual(summarize(db,'pilot')['rounds'][0]['state'],'suggestions')
    def test_distinct_panels(self):
        with tempfile.TemporaryDirectory() as name:
            db=Ledger(Path(name)/'log')
            t=start(db,None,'pilot','codex','How to recover?',adaptive=True,round_no=20,
                    call=lambda *a:dict(model='local',text='test'))['ticket']
            for panel,kind in [('one','reused'),('two','fresh')]:
                checkpoint(db,'pilot','codex',t,20,panel,kind,'inconclusive',dict(errors=3,words=12),'fixture',[],'c'*64,1)
            d=summarize(db,'pilot')['rounds'][0]
            self.assertEqual([m['kind'] for m in d['measurements']],['reused','fresh'])
            self.assertIn('open',d['flags'])
            self.assertIn('no review',d['flags'])
