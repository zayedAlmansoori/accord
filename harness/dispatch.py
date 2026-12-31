import json,hashlib,sys,subprocess,os
from pathlib import Path
from contextvars import ContextVar
active_call=ContextVar('active_call',default=None)
HOME=Path(__file__).resolve().parent
if sys.platform == 'linux':
    from linux_host import private_dir, load_key
    DATA = private_dir(Path(os.environ.get('ACCORD_HUB_DATA', Path.home()/'.local/share/accord/state')))
    load_key(DATA, 'gateway.key')
else:
    DATA=Path(os.environ.get('ACCORD_HUB_DATA',HOME.parent/'.local'/'standup')).resolve()
CONFIG=DATA/'local.json'
def read(p):return json.loads(p.read_text(encoding='utf-8-sig'))
def enc(o):return json.dumps(o,ensure_ascii=True,separators=(',',':'),sort_keys=True)
def key(s):return hashlib.sha256(s.encode()).hexdigest()
def ask(who,text,timeout=100,*,usage=False):
    assert who in ('codex','claude','opencode')
    info=read(CONFIG)
    config=dict(kind='stdio',argv=[info['python'],'-B',str(HOME/'worker.py'),str(CONFIG),who]+(['--usage'] if usage else []),timeout=timeout)
    buf=enc(dict(config=config,prompt=dict(text=text))).encode()
    import time,sqlite3
    started=time.monotonic()
    event=active_call.get()
    if event is not None:event.update(peer=who,sent=len(buf),timeout_s=timeout,started_ns=time.time_ns(),broker=__import__('hashlib').sha256(Path(info['broker']).read_bytes()).hexdigest() if Path(info['broker']).is_file() else None)
    status='dispatch_error'
    size=0
    try:
        result=subprocess.run([info['broker']],input=buf,capture_output=True,timeout=timeout+11,creationflags=0x08000000 if os.name=='nt' else 0,
                              env=dict(os.environ,ACCORD6_KEY_FILE=str(DATA/'gateway.key')) if sys.platform=='linux' else None)
        size=len(result.stdout)
        if result.returncode:
            status='gateway_error'
            return {'error':'gateway unavailable or timed out'}
        status='invalid_reply'
        reply=json.loads(result.stdout)
        status='ok' if str(reply.get('text') or '').strip() else ('worker_error' if reply.get('error') else 'empty')
        return reply
    except subprocess.TimeoutExpired:
        status='timeout'
        raise
    finally:
        ms=round((time.monotonic()-started)*1000)
        if event is not None:event.update(broker_ms=ms,received=size,status=status)
        try:
            db=sqlite3.connect(DATA/'transport.sqlite',timeout=.25)
            try:
                with db:
                    db.execute('CREATE TABLE IF NOT EXISTS calls(at INTEGER,peer TEXT,status TEXT,elapsed_ms INTEGER,sent INTEGER,received INTEGER)')
                    db.execute("DELETE FROM calls WHERE at<unixepoch()-2592000")
                    db.execute("INSERT INTO calls VALUES(unixepoch(),?,?,?,?,?)",(who,status,ms,len(buf),size))
                    if event is not None:
                        db.execute('CREATE TABLE IF NOT EXISTS links(at INTEGER,attempt TEXT PRIMARY KEY,phase TEXT,peer TEXT,status TEXT,elapsed_ms INTEGER,sent INTEGER,received INTEGER)')
                        db.execute("DELETE FROM links WHERE at<unixepoch()-2592000")
                        db.execute("INSERT INTO links VALUES(unixepoch(),?,?,?,?,?,?,?)",(event['attempt'],event['phase'],who,status,ms,len(buf),size))
            finally:db.close()
        except sqlite3.Error:
            if event is not None:event['metrics_missing']=True
            print('transport metrics unavailable',file=sys.stderr)
