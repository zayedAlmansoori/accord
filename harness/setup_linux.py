"""Create per-user MCP descriptors after the offline checks pass."""
import json
from pathlib import Path
import shutil
import sys

from linux_host import load_key, private_dir


def write_new(path, value):
    try:
        with path.open("x", encoding="utf-8") as out:
            json.dump(value, out, indent=2)
            out.write("\n")
    except FileExistsError:
        print("Keeping", path)


def configure(root, broker):
    state = private_dir(root / "state")
    for name in ("storage.key", "gateway.key"):
        load_key(state, name)
    write_new(state / "local.json", {
        "python": sys.executable, "broker": str(broker.resolve(strict=True)),
        "codex": shutil.which("codex"), "claude": shutil.which("claude"),
        "roster": str(state / "roster.json"),
    })
    bridge = Path(__file__).resolve().with_name("bridge.py")
    for role in ("codex", "claude", "opencode"):
        write_new(root / f"{role}.server.json", {
            "command": sys.executable, "args": ["-B", str(bridge), role],
            "env": {"ACCORD_HUB_DATA": str(state), "ACCORD_STUDY_DIR": str(state)},
        })



if __name__ == "__main__":
    configure(private_dir(Path(sys.argv[1])), Path(sys.argv[2]))
    print("Ready. Settings:", sys.argv[1])
