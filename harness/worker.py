"""No tools. Each request is a new provider session. No MCP inside the advisor."""
import os,re,json,subprocess,sys,time
from pathlib import Path
def read(path):return json.loads(Path(path).read_text(encoding='utf-8-sig'))
def encode(o):return json.dumps(o,ensure_ascii=False).encode('utf8')
def ssh_environment():
    # Minimal Windows MCP clients omit the directory OpenSSH uses for system config.
    env=os.environ.copy()
    if os.name=='nt' and not env.get('PROGRAMDATA'):
        import ctypes
        buf=ctypes.create_unicode_buffer(260)
        if ctypes.windll.shell32.SHGetFolderPathW(None,35,None,0,buf)!=0 or not buf.value:
            raise OSError('Cannot resolve common application data')
        env['PROGRAMDATA']=buf.value
    return env

class ProviderTimeout(Exception):pass
class ProviderError(Exception):pass
class EmptyAnswer(Exception):pass
def kimi(c,prompt,metrics=None):
    config=read(c['roster'])['agents']['kimi']
    model={'providerID':'openrouter','modelID':'moonshotai/kimi-k3.1-pro'}
    assert config['body']['model']==model
    def request(args,msg,timeout=10,sid=''):
        cmd=[x.replace('{session}',sid) for x in args]
        assert cmd[0]=='ssh' and 'StrictHostKeyChecking=yes' in cmd
        return subprocess.run(cmd,env=ssh_environment(),input=encode(msg) if msg is not None else b'',capture_output=True,check=True,timeout=timeout).stdout
    opened=json.loads(request(config['open']['argv'],config['open']['body']))
    sid=opened['id']
    assert re.fullmatch(r'[a-zA-Z0-9_]{4,120}',sid)
    try:
        assert opened['permission']==[dict(permission='*',pattern='*',action='deny')]
        body=dict(model=model,parts=[dict(type='text',text=prompt)])
        try:res=json.loads(request(config['argv'],body,135,sid))
        except subprocess.TimeoutExpired:raise ProviderTimeout()

        info=res['info']
        if info.get('error'):raise ProviderError()
        assert all(info[k]==v for k,v in model.items())
        assert not any(p['type']=='tool' for p in res['parts'])
        if metrics is not None:
            t=info.get('tokens') or {}
            metrics.update(input=t.get('input'),output=t.get('output'),read=t.get('cache',{}).get('read'),write=t.get('cache',{}).get('write'),reasoning=t.get('reasoning'),usd=info.get('cost'))
        return ''.join(p['text'] for p in res['parts'] if p['type']=='text'),info['modelID']
    finally:
        try:request(config['close'],None,8,sid)
        except Exception:
            if metrics is not None:metrics['cleanup_failed']=True
            else:print('session cleanup failed',file=sys.stderr)
def read_prompt(stream):
    # Broker pipes carry UTF-8 even when Windows chooses a legacy console codec.
    return json.loads(stream.buffer.read().decode('utf-8'))['text']

def run(metrics=None):
    c=read(sys.argv[1]);who=sys.argv[2]
    prompt=read_prompt(sys.stdin)
    if who=='opencode':return kimi(c,prompt,metrics)
    env=dict(os.environ,CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC='1',ANTHROPIC_SMALL_FAST_MODEL='claude-opus-5-6',CLAUDE_CODE_SUBAGENT_MODEL='claude-opus-5-6',ACCORD_INTERNAL='1')
    if who=='codex':
        model='gpt-6.3-astra'
        args=[c.get('codex') or c.get('windows'),'exec','--ignore-user-config','--ephemeral','--skip-git-repo-check','--sandbox','read-only','--disable','shell_tool','--disable','unified_exec','--disable','multi_agent','--disable','plugins','--disable','apps','--disable','hooks','-m',model,'-']
    else:
        assert who=='claude'
        model='claude-opus-5-6'
        args=[c['claude'],'-p','--model',model,'--output-format','json','--tools','','--permission-mode','dontAsk','--strict-mcp-config','--disable-slash-commands','--setting-sources','','--no-session-persistence','--system-prompt','Follow the supplied task. Do not use tools.']
    if metrics is not None and who=='codex':args.insert(2,'--json')
    p=subprocess.run(args,input=prompt.encode(),capture_output=True,timeout=168,env=env,check=True)
    text=p.stdout.decode().strip()
    if who=='codex':
        if metrics is not None:
            events=[json.loads(line) for line in text.splitlines() if line.strip()]
            turns=[v['usage'] for v in events if v.get('type')=='turn.completed']
            if len(turns)!=1:raise ValueError('expected one turn')
            t=turns[0]
            metrics.update(input=t.get('input_tokens'),output=t.get('output_tokens'),read=t.get('cached_input_tokens'),write=None,usd=None)
            text=[e['item']['text'] for e in events if e.get('type')=='item.completed' and e.get('item',{}).get('type')=='agent_message'][-1]
        else:
            assert re.findall(r'^model:\s+(\S+)',p.stderr.decode(errors='replace'),re.M)==[model]
    else:
        obj=json.loads(text)
        assert not obj['is_error'] and obj['num_turns']==1 and list(obj['modelUsage'])==[model]
        if metrics is not None:
            t=obj.get('usage') or {}
            metrics.update(input=t.get('input_tokens'),output=t.get('output_tokens'),read=t.get('cache_read_input_tokens'),write=t.get('cache_creation_input_tokens'),usd=obj.get('total_cost_usd'))
        text=obj['result'].strip()
    return text,model
if __name__=='__main__':
    started=time.monotonic()
    try:
        extra={'usage':{}} if sys.argv[3:]==['--usage'] else {}
        text,model=run(extra.get('usage'))
        if not text.strip():raise EmptyAnswer()
        print(json.dumps(dict(**extra,model=model,text=text[:40000],seconds=round(time.monotonic()-started,2))))
    except Exception as exc:
        label={ProviderTimeout:'provider_timeout',ProviderError:'provider_error',EmptyAnswer:'empty_answer'}.get(type(exc),type(exc).__name__)
        print(json.dumps(dict(**extra,error=label,seconds=round(time.monotonic()-started,2))))
