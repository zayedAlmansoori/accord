import json,sqlite3,unittest,tempfile,subprocess
from pathlib import Path
from unittest.mock import patch
import dispatch
from feedback import Ledger
from open_advice import start
from adaptive import select
from pitfalls import lookup,review

class Adaptive(unittest.TestCase):
    def test_camera(self):
        with tempfile.TemporaryDirectory() as d:
            log=Ledger(Path(d)/'log')
            query='private camera playback'
            cases=[
                ('remote timeout','Remote timeout requires a separate tunnel probe'),
                ('recording missing','Recording missing near the live boundary needs a completed segment'),
                ('thumbnail failure','Thumbnail failure on decimal event identifiers requires strict dotted identifiers'),
                ('local connection','Local connection checks must run from another device'),
                ('offline cache','Offline cache needs a disconnected playback test'),
                ('empty review','Empty review means unavailable advice')]
            def fake(*args):return dict(model='test',text='fixture')
            for i,(topic,lesson) in enumerate(cases):
                r=start(log,None,'fixture','codex',query,call=fake)
                t=r['ticket']
                log.decide(t,'codex',{x['id']:'defer' for x in r['suggestions']})
                log.observe(t,'codex','Synthetic replay for '+topic,False,call=fake)
                log.complete(t,'codex',lesson,[query])
            baseline=lookup(log,'fixture',query,limit=15)
            fixed=refreshed=adaptive=0
            for topic,lesson in cases:
                fixed+=baseline[0]['warning']==lesson
                refreshed+=lookup(log,'fixture',query+' '+topic,limit=15)[0]['warning']==lesson
                x=select(log,'fixture',query,topic)
                adaptive+=x['pitfalls'][0]['warning']==lesson
                self.assertFalse(select(log,'unrelated',query,topic)['order'])
            print('Camera fixture first match, static/refreshed/adaptive:',fixed,refreshed,adaptive)
            self.assertEqual(adaptive,6)
            self.assertEqual(select(log,'fixture',query,warnings=False)['order'],[])
            ref=baseline[0]['reference']
            review(log,'fixture','codex',ref,1,'retired','Expired fixture')
            self.assertNotIn(ref,select(log,'fixture',query)['order'])
            prompts=[]
            def peer(who,text,timeout):
                prompts.append(text);return fake()
            start(log,None,'fixture','codex','What could go wrong?',query,call=peer,adaptive=True)
            self.assertEqual(prompts,['What could go wrong?']*2)

    def test_telemetry(self):
        with tempfile.TemporaryDirectory() as d,patch.object(dispatch,'DATA',Path(d)),patch.object(dispatch,'read',return_value=dict(python='p',broker='b')),patch.object(dispatch.subprocess,'run') as run:
            run.side_effect=[subprocess.CompletedProcess([],0,b'{"text":"private-content"}'),subprocess.CompletedProcess([],0,b'{}'),subprocess.CompletedProcess([],1,b''),subprocess.TimeoutExpired('test',1)]
            for _ in range(3):dispatch.ask('claude','private-query')
            with self.assertRaises(subprocess.TimeoutExpired):dispatch.ask('claude','private-query')
            db=sqlite3.connect(Path(d)/'transport.sqlite')
            self.assertEqual([r[0] for r in db.execute('select status from calls order by rowid')],['ok','empty','gateway_error','timeout'])
            self.assertNotIn('private-',str(list(db.iterdump())))
            db.close()
