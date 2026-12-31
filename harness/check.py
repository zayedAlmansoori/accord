import asyncio,sys,os
from pathlib import Path
from mcp import ClientSession,StdioServerParameters
from mcp.client.stdio import stdio_client
from contextlib import AsyncExitStack
async def request(session,tool_name,**kwargs):
    r=await session.call_tool(tool_name,kwargs)
    assert not r.isError,r.content[0].text[:130]
    return r.structuredContent or __import__("json").loads(r.content[0].text)
async def main():
    env={k:os.environ[k] for k in ("ACCORD_HUB_DATA","ACCORD_STUDY_DIR") if k in os.environ}
    async with AsyncExitStack() as stack:
        clients={}
        for who in ('codex','claude','opencode'):
            server=StdioServerParameters(command=sys.executable,env=env,args=['-B',str(Path('bridge.py').resolve()),who])
            streams=await stack.enter_async_context(stdio_client(server))
            session=await stack.enter_async_context(ClientSession(*streams))
            await session.initialize()
            assert {t.name for t in (await session.list_tools()).tools}=={'poll','submit','status','standup','decide','observe','complete','inbox','recall','correct','procedure_history','procedure_catalog','assemble_context','pitfalls','review_pitfall','socratic','adaptive_recall','refresh_lessons','round_result'}
            clients[who]=session
        checks=[await request(c,'status') for c in clients.values()]
        assert len({r['pid'] for r in checks})==1
        print('all three roles on',checks[0]['pid'],flush=True)
        assert (await request(clients['codex'],'submit',proposal='sample token=NEVER_SEND_FIXTURE'))['state']=='rejected'
        if '--live' not in sys.argv:return
        jobs={}
        for who,p in [('claude','I own puzzle accessibility. I plan to add VoiceOver labels at each board position. Suggest one edge case to check.'),('opencode','I own campaign balance. I plan to check move budgets with fixed seeds. Suggest one test for scoring mistakes.')]:
            reply=await request(clients[who],'submit',proposal=p)
            jobs[who]=reply['ticket']
            assert 'error' in await request(clients['codex'],'poll',ticket=jobs[who])
        for who,t in jobs.items():
            for i in range(110):
                s=await request(clients[who],'poll',ticket=t)
                if s['state']!='waiting':break
                await asyncio.sleep(1)
            print(who,s['state'],[a['model'] for a in s['advice'].values()],s['failures'],flush=True)
            assert s['state']=='ready'
if __name__=='__main__':asyncio.run(main())
