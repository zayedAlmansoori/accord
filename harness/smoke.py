"""Run the compiled dispatcher and all local MCP roles without model calls."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def main():
    folder = Path(__file__).resolve().parent
    broker = Path(sys.argv[1]).resolve(strict=True)
    # A local, tool-free echo process exercises the real gateway framing.
    echo = "import json,sys; sys.stdout.buffer.write(sys.stdin.buffer.read())"
    request = dict(config=dict(kind="stdio", argv=[sys.executable, "-B", "-c", echo],
                               timeout=10), prompt={"text": "café 👋 مرحبا"})
    gateway_env = os.environ.copy()
    with tempfile.TemporaryDirectory() as keys:
        if sys.platform == "linux":
            from linux_host import load_key
            load_key(Path(keys), "gateway.key")
            gateway_env["ACCORD6_KEY_FILE"] = str(Path(keys) / "gateway.key")
        response = subprocess.run([broker], env=gateway_env, input=json.dumps(request).encode(),
                                  capture_output=True, timeout=30, check=True)
    if json.loads(response.stdout) != request["prompt"]:
        raise RuntimeError("dispatcher round trip failed")
    print("Dispatcher Unicode round trip passed", flush=True)
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, ACCORD_HUB_DATA=tmp, ACCORD_STUDY_DIR=tmp)
        # Start and shut down only the isolated fixture's listener.
        (Path(tmp) / "local.json").write_text(json.dumps({"python": sys.executable}))
        server = subprocess.Popen([sys.executable, "-B", "hub.py", "serve"],
                                  cwd=folder, env=env)
        try:
            deadline = time.monotonic() + 10
            while not (Path(tmp) / "auth.bin").is_file():
                if server.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError("test hub did not start")
                time.sleep(.1)
            subprocess.run([sys.executable, "-B", "check.py"], cwd=folder, env=env,
                           check=True, timeout=60)
        finally:
            if server.poll() is None and os.name != 'nt':
                server.terminate()
            elif server.poll() is None:
                # Windows venv launchers can leave the child holding hub.lock.
                # Stop only this smoke test's process tree before temp cleanup.
                subprocess.run(
                    [str(Path(os.environ["SystemRoot"]) / "System32" / "taskkill.exe"),
                     "/PID", str(server.pid), "/T", "/F"],
                    check=True, timeout=10, stdout=subprocess.DEVNULL,
                )
            server.wait(timeout=10)


if __name__ == "__main__":
    main()
