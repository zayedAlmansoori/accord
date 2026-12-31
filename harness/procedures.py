"""Local, revisioned task checklists. No procedure text is dispatched to peers."""
import os,json,re,time,sqlite3,unicodedata
from pathlib import Path
from dispatch import DATA,key,enc
from feedback import clean,need,scope_of,wrap,unwrap
from hub import AGENTS
from contextlib import contextmanager

def words(text):
    def stem(w):
        if len(w)>4 and w.endswith('ies'):return w[:-3]+'y'
        if len(w)>3 and w.endswith('s') and not w.endswith(('ss','us','is')):return w[:-1]
        return w
    return {stem(w) for w in re.findall(r'[^\W_]+',unicodedata.normalize('NFKC',text).casefold())}
def fingerprint(scope,name):return key(enc([scope,name]))
def workspace():
    path = str(Path.cwd().resolve())
    return 'local-'+key(path.casefold() if os.name=='nt' else path)[:24]
def valid_name(name):
    need(isinstance(name,str) and re.fullmatch('[a-z][a-z0-9-]{2,55}',name),'use a generic lowercase task-step slug')
    return name
class Procedures:
    def __init__(self,path=None):
        self.path=Path(path or DATA/'procedures.sqlite')
        with self.tx(True) as c:
            c.executescript('''
CREATE TABLE IF NOT EXISTS revisions(scope TEXT, slot TEXT, version INTEGER, data BLOB, PRIMARY KEY(scope,slot,version));
CREATE TABLE IF NOT EXISTS lookup(scope TEXT, token TEXT, slot TEXT, version INTEGER, PRIMARY KEY(scope,token,slot));
CREATE INDEX IF NOT EXISTS by_rule ON lookup(scope,slot);''')
    @contextmanager
    def tx(self,write=False):
        c=sqlite3.connect(self.path,timeout=8)
        try:
            c.execute('BEGIN IMMEDIATE' if write else 'BEGIN')
            yield c
            c.commit()
        finally:c.close()
    @staticmethod
    def scope(project,shared):
        return key('account-procedures-v1') if shared else scope_of(project)
    @staticmethod
    def unpack(scope,slot,version,blob):
        v=json.loads(unwrap(blob))
        need(v['version']==version and v['scope']==scope and fingerprint(scope,v['name'])==slot,'procedure integrity mismatch')
        return v
    def history(self,project,name,shared=False):
        scope=self.scope(project,shared);slot=fingerprint(scope,valid_name(name))
        with self.tx() as c:
            return [self.unpack(scope,slot,n,b) for n,b in c.execute('SELECT version,data FROM revisions WHERE scope=? AND slot=? ORDER BY version DESC',(scope,slot))]
    def correct(self,role,project,name,triggers,step,shared=False,expected=0,retire=False):
        need(role in AGENTS and type(expected)==int and expected>=0,'invalid role or revision')
        scope=self.scope(project,shared);slot=fingerprint(scope,valid_name(name))
        if retire:
            need(expected>0,'give current revision to retire')
            step='';triggers=[]
        else:
            step=clean(step,340)
            need(isinstance(triggers,list) and 1<=len(triggers)<=16,'use 1 to 16 distinctive task phrases')
            triggers=sorted(set(clean(t,80).casefold() for t in triggers))
            need(all(1<=len(words(t))<=6 for t in triggers),'invalid task phrase')
        rule=dict(name=name,scope=scope,shared=shared,step=step,triggers=triggers,retired=retire)
        with self.tx(True) as c:
            row=c.execute('SELECT version,data FROM revisions WHERE scope=? AND slot=? ORDER BY version DESC LIMIT 1',(scope,slot)).fetchone()
            if row:
                old=self.unpack(scope,slot,*row)
                if all(old[k]==v for k,v in rule.items()):return old
            need(expected==(row[0] if row else 0),'read history and supply current revision to change this procedure')
            v=dict(**rule,version=expected+1,role=role,created_ns=time.time_ns(),source='owner-reported user correction')
            c.execute('INSERT INTO revisions VALUES(?,?,?,?)',(scope,slot,v['version'],wrap(enc(v).encode())))
            c.execute('DELETE FROM lookup WHERE scope=? AND slot=?',(scope,slot))
            tokens={w for t in triggers for w in words(t)}
            c.executemany('INSERT INTO lookup VALUES(?,?,?,?)',[(scope,fingerprint(scope,w),slot,v['version']) for w in tokens])
            return v
    def catalog(self,project):
        """Return only local task slugs with active rules, never their instructions."""
        names=set()
        with self.tx() as c:
            for shared in (True,False):
                scope=self.scope(project,shared)
                for slot,n,blob in c.execute("SELECT slot,version,data FROM revisions JOIN (SELECT DISTINCT scope,slot,version FROM lookup WHERE scope=?) USING(scope,slot,version)",(scope,)):
                    names.add(self.unpack(scope,slot,n,blob)['name'])
        return sorted(names)
    def match(self,project,query,task_phrases=None,names=None):
        result=self._match(project,query)
        if task_phrases:
            need(type(task_phrases)==list and len(task_phrases)<=8,'up to eight task phrases')
            matched={v['name'] for v in result}
            for phrase in task_phrases:
                for item in self._match(project,clean(phrase,120)):
                    if item['name'] not in matched:
                        matched.add(item['name'])
                        result.append(item)
        if names:
            need(type(names)==list and len(names)<=12,'up to twelve procedure names')
            found={x['name'] for x in result}
            for name in names:
                if name in found:continue
                for shared in (False,True):
                    history=self.history(project,name,shared)
                    if history and not history[0]['retired']:
                        result.append({k:history[0][k] for k in ['name','step','version','shared','role','source']})
                        found.add(name)
                        break
        return result
    def _match(self,project,query):
        q=words(clean(query,1200))
        if not q:return []
        hits={}
        with self.tx() as c:
            for shared in [True,False]:
                scope=self.scope(project,shared)
                params=[scope]+[fingerprint(scope,w) for w in q]
                sql='SELECT DISTINCT slot,version FROM lookup WHERE scope=? AND token IN ('+','.join('?' for _ in q)+')'
                for slot,n in c.execute(sql,params):
                    b=c.execute('SELECT data FROM revisions WHERE scope=? AND slot=? AND version=?',(scope,slot,n)).fetchone()
                    need(b,'incomplete procedure index')
                    v=self.unpack(scope,slot,n,b[0])
                    if not v['retired'] and any(words(t)<=q for t in v['triggers']):
                        hits[v['name']]={k:v[k] for k in ['name','step','version','shared','role','source']}
        result=[];seen=set()
        for name in sorted(hits):
            item=hits[name];signature=' '.join(item['step'].casefold().split())
            if signature not in seen:result.append(item);seen.add(signature)
        return result
