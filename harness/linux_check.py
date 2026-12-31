"""Offline Linux integration check with two synthetic CLI executables."""
import asyncio
from concurrent.futures import ThreadPoolExecutor
from multiprocessing import AuthenticationError
from multiprocessing.connection import Client
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from check import ClientSession, StdioServerParameters, request, stdio_client
from setup_linux import configure

HERE = Path(__file__).resolve().parent
LESSON = "Verify duplicate delivery after a lost reply."
CLI = """#!/usr/bin/env python3
import json, sys
prompt = sys.stdin.read()
assert prompt
if sys.argv[1] == 'exec':
    model = sys.argv[sys.argv.index('-m')+1]
    if '--json' in sys.argv:
        print(json.dumps(dict(type='item.completed',item=dict(type='agent_message',text='Test duplicate delivery.'))))
        print(json.dumps(dict(type='turn.completed',usage={})))
    else:
        print('model: '+model, file=sys.stderr)
        print('Test duplicate delivery.')
else:
    model = sys.argv[sys.argv.index('--model')+1]
    print(json.dumps(dict(is_error=False,num_turns=1,modelUsage={model:{}},result='Simulate a lost reply.')))
"""


async def exercise(root, role, pid, first):
    settings = json.loads((root / f"{role}.server.json").read_text())
    params = StdioServerParameters(**settings, cwd=str(root))
    async with stdio_client(params) as streams, ClientSession(*streams) as client:
        await client.initialize()
        assert (await request(client, "status"))["pid"] == pid
        if not first:
            recalled = await request(client, "recall", query="duplicate delivery")
            assert recalled["memory"][0]["lesson"] == LESSON
            return
        for mode in (True, False):
            result = await request(client, "standup", open_advice=mode,
                                   proposal="Test duplicate delivery after a lost reply.")
            assert result["state"] == "ready", result.get("failures")
            assert set(result["advice"]) == {"codex", "claude"}
            ticket = result["ticket"]
            choices = {item["id"]: "accept" for item in result["suggestions"]}
            await request(client, "decide", ticket=ticket, choices=choices)
            review = await request(client, "observe", ticket=ticket,
                                   summary="One delivery after retry.", passed=True)
            replies = review["result"]["replies"]
            assert set(replies) == {"codex", "claude"}
            assert all("text" in reply for reply in replies.values())
            await request(client, "complete", ticket=ticket, lesson=LESSON)


def cold_start(env, state):
    # Release three fresh service processes together, with no active listener.
    code = """from hub import serve
print('ready', flush=True)
input()
serve()
"""
    children = []
    try:
        for _ in range(3):
            children.append(subprocess.Popen(
                [sys.executable, "-B", "-c", code], cwd=HERE, env=env,
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True))
        for child in children:
            if child.stdout.readline().strip() != "ready":
                raise RuntimeError("Service did not initialize")
        for child in children:
            child.stdin.write("\n")
            child.stdin.flush()
        deadline = time.monotonic() + 5
        while sum(p.poll() is None for p in children) > 1 and time.monotonic() < deadline:
            time.sleep(.05)
        winners = [p.pid for p in children if p.poll() is None]
        assert len(winners) == 1 and all(p.returncode in (None, 0) for p in children)
        try:
            with Client(str(state / "hub.sock"), "AF_UNIX", authkey=b"incorrect"):
                raise AssertionError("Invalid authentication accepted")
        except AuthenticationError:
            pass

        def connect(role):
            query = "import sys; from hub import rpc; print(rpc(sys.argv[1])['pid'])"
            return int(subprocess.check_output([sys.executable, "-B", "-c", query, role],
                                               cwd=HERE, env=env, timeout=10))

        with ThreadPoolExecutor(3) as pool:
            assert set(pool.map(connect, ("codex", "claude", "opencode"))) == set(winners)
        print("Concurrent cold start and invalid authentication checks passed")
    finally:
        for child in children:
            child.terminate()
            child.communicate(timeout=5)


def run(broker):
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        state = root / "state"
        configure(root, broker)
        cli = root / "fixture"
        cli.write_text(CLI)
        cli.chmod(0o700)
        config = state / "local.json"
        settings = json.loads(config.read_text())
        settings.update(codex=str(cli), claude=str(cli))
        config.write_text(json.dumps(settings))
        env = dict(os.environ, ACCORD_HUB_DATA=str(state), ACCORD_STUDY_DIR=str(state))
        for role in ("opencode", "codex"):
            cmd = [sys.executable, "-B", str(HERE / "hub.py"), "serve"]
            previous = (state / "hub.sock").stat().st_ctime_ns if role == "codex" else None
            proc = subprocess.Popen(cmd, env=env)
            try:
                deadline = time.monotonic() + 10
                while True:
                    try:
                        if (state / "hub.sock").stat().st_ctime_ns != previous:
                            break
                    except FileNotFoundError:
                        pass
                    if proc.poll() is not None or time.monotonic() >= deadline:
                        raise RuntimeError("Linux listener unavailable")
                    time.sleep(.05)
                subprocess.run(cmd, env=env, check=True, timeout=5)
                asyncio.run(exercise(root, role, proc.pid, role == "opencode"))
            finally:
                proc.terminate()
                proc.wait(timeout=5)
        cold_start(env, state)
        assert LESSON.encode() not in (state / "study.sqlite").read_bytes()
        print("Offline advice, review, restart and cross-client recall passed")


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve(strict=True))
