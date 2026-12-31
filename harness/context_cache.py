"""Standalone context assembly. This caches serialized data, never model answers."""
from dataclasses import dataclass
from threading import RLock
from dispatch import enc,key
from feedback import need

@dataclass(frozen=True)
class Packet:
    prefix:str
    suffix:str
    reused:bool
    revision:str
    @property
    def text(self):return self.prefix+self.suffix

class ContextCache:
    """One instance per scope and consumer. Caller supplies authorized snapshots.
    On revocation drop the entire instance. Deltas are for non-sensitive edits.
    """
    def __init__(self,scope,model,mode,hot=96):
        need(mode in ('A','B','C','D','E') and 1<=hot<=1000,'invalid layout')
        self.mode=mode
        self.identity=key(enc(['layout-1',scope,model,mode,hot]))
        self.hot=hot
        self.lock=RLock()
        self.clear()
    def clear(self):
        with self.lock:
            self.base=None
            self.prefix=None
            self.marker=None
            self.latest=None
    def assemble(self,snapshot,selected,task,header,*,sequence,hot_names=None,hard_reset=False):
        """Keys map to immutable rule strings. Latest authoritative snapshot only."""
        with self.lock:
            need(type(sequence)==int and sequence>=0,'invalid revision')
            need(all(type(k)==str and type(v)==str for k,v in snapshot.items()),'invalid snapshot')
            source=dict(snapshot) if self.mode!='A' else {}
            version=key(enc(source))
            if self.latest is not None:
                n,h=self.latest
                need(sequence>n or (sequence==n and version==h),'stale or conflicting revision')
            slots=sorted(source) if hot_names is None else sorted(set(hot_names)&source.keys())
            selected=sorted(set(selected)&source.keys())
            mode=self.mode
            if mode=='C':dense=source
            elif mode in ('D','E'):dense={k:source[k] for k in slots[:self.hot]}
            else:dense={}
            base=dense
            if mode=='E' and self.base is not None and not hard_reset and dense.keys()==self.base.keys():
                changed=sum(self.base[k]!=v for k,v in dense.items())
                if changed<=max(2,len(dense)//4):base=self.base
            marker=key(enc([self.identity,header,base]))
            reused=mode in 'CDE' and not hard_reset and self.marker==marker
            prefix=self.prefix if reused else header+('\nStable rules '+enc(base) if base else '')+'\n'
            extra={}
            if mode=='B':
                extra={'catalog':sorted(source),'matches':{k:source[k] for k in selected}}
            if mode in ('D','E'):
                extra['matches']={k:source[k] for k in selected if k not in base}
            if mode=='E':
                extra['revisions']={k:v for k,v in dense.items() if v!=base[k]}
            if mode=='B':suffix='Task '+enc(task)+'\nRetrieved '+enc(extra)
            else:suffix=('Updates '+enc(extra)+'\n' if extra else '')+'Task '+enc(task)
            self.latest=sequence,version
            self.base=base
            self.marker=marker
            self.prefix=prefix
            return Packet(prefix,suffix,reused,version)
