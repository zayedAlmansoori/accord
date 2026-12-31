# Accord advisor harness

This directory contains the Windows MCP service that coordinates Codex, Claude Code and OpenCode. One client owns implementation. The other two advise independently. The [Rust protocol](../protocol/) and [gateway](../gateway/) have no dependency on this Python application.

## How a consultation works

1. Start [bridge.py](bridge.py) as the role of the current client. The process working directory defines project scope. Use the same working directory to share a project's lessons across clients. Keep different projects in different directories.
2. Read procedure_catalog and recall. The normal standup path in [open_advice.py](open_advice.py) calls both other roles concurrently. [adaptive.py](adaptive.py) retrieves prior evidence locally for the worker. Advisors receive a short sanitized proposal. Keep sensitive tasks offline. Screening is incomplete.
3. [dispatch.py](dispatch.py) supplies trusted local configuration to [dispatcher.rs](dispatcher.rs). It calls the gateway, which starts [worker.py](worker.py). The wrappers request independent sessions with tools disabled. Provider commands and model IDs are version-sensitive. Review them before use.
4. Call decide for each suggestion. The worker alone implements and tests. Call refresh_lessons on material discoveries. With numbered adaptive evaluations, record round_result with the actual references used, panel, measurements and artifact digest.
5. Call observe with an accurate sanitized outcome. Review the replies, retest any fixes, and call complete with a reusable lesson. Use inbox to recover the same ticket. A delivered suggestion does not automatically create a lesson. The client must close the loop. Failed work can create advisory warnings. A self-reported success is distinct from a verified receipt.

The default open path records a ticket directly. The separate submit/poll path goes through [hub.py](hub.py) and [cycle.py](cycle.py). Hub counters cover only that path. Use the ledger for completed outcomes. Other modules support Socratic consultation, hybrid retrieval, procedure revisions, context caching, protected traces and local reports. The [learning experiments](../learning/) and passive observers are opt-in. Nothing here activates a production rollout.

## Windows setup

Run these commands from the repository root in PowerShell.

| Command | Action |
| --- | --- |
| `.\setup.cmd` | Install missing prerequisites with WinGet, build the dispatcher and run local checks. |
| `.\setup.cmd -DemoOnly` | Run the protocol demo only. |
| `.\setup.ps1` | Use existing system prerequisites. |

Full setup uses Rust, Visual Studio C++ Build Tools and Python 3.12. The C++ tools can require several gigabytes. If WinGet is unavailable, install the missing prerequisite shown in the error, reopen PowerShell and retry.

Settings are stored in `%LOCALAPPDATA%\AccordAlpha`. Rerunning setup preserves them.

## Reproduce the offline checks

Use Windows, PowerShell, Python 3.12 with pip, and a working Rust toolchain. From the repository root run these commands. The virtual environment stays outside the checkout.

```powershell
$envDir = Join-Path $env:LOCALAPPDATA 'AccordAdvisorEnv'
py -3.12 -m venv $envDir
$py = Join-Path $envDir 'Scripts/python.exe'
& $py -m pip install -r harness/requirements.txt
cargo build --locked --release --example accord-dispatch
$broker = (Resolve-Path target/release/examples/accord-dispatch.exe).Path
& $py -B harness/smoke.py $broker
Push-Location harness
& $py -B -m unittest discover
Pop-Location
```

If CARGO_TARGET_DIR is set, use its release/examples directory instead. Run without Python optimization because the wrappers and checks use assertions. The smoke check round-trips multilingual text through the compiled gateway and launches a temporary named-pipe hub. It checks all three MCP clients and stops only its own test listener. It needs no provider account. The offline suite exercises the lifecycle with fixtures, including partial replies, review, recovery and persistence.

## Connect your clients

Run setup.cmd from the extracted project first. It leaves your clients untouched. The default settings folder is <code>%LOCALAPPDATA%\AccordAlpha</code>.

1. Open <code>state\local.json</code>. Confirm Python and broker paths, and supply any missing signed-in CLI paths. Review the model choices in worker.py before sending a proposal.
2. Choose the matching server definition in codex.server.json, claude.server.json or opencode.server.json. Each is a single server descriptor. Copy its command, arguments and environment into the client's MCP settings under **accord**. Some clients use TOML or a settings screen instead of JSON.
3. Restart that client and call **status**. This checks the local service without querying a model. Listed roles indicate routing, not verified provider access.
4. Configure only providers you intend to use. The optional remote OpenCode route requires a separate private roster and remote setup below. No roster or remote credential is installed automatically.

Keep the source folder in place. If you move it, update the bridge path in your client settings. To remove Accord, unregister the MCP entries first. Keep your private state if you want to retain lessons.

## Manual configuration

Use a private directory outside the checkout. Never commit live configuration. Start from the following templates and replace all example values before calling a provider.

```powershell
$env:ACCORD_HUB_DATA = Join-Path $env:LOCALAPPDATA 'AccordAdvisor'
New-Item -ItemType Directory -Force $env:ACCORD_HUB_DATA | Out-Null
Copy-Item harness/local.example.json "$env:ACCORD_HUB_DATA/local.json" -Confirm
Copy-Item harness/roster.example.json "$env:ACCORD_HUB_DATA/roster.json" -Confirm
```

- Set python to the full interpreter path with dependencies and pythonw.exe alongside it. Set broker to the compiled example. Set windows and claude to the signed-in CLI executables. Set roster to the absolute private roster filename.
- The OpenCode example assumes an existing SSH alias, a verified host key, an OpenCode endpoint reachable on that host and a private curl configuration there. Adapt the address and workspace to the deployment. Never put authentication headers in commands or a tracked file. Session creation must return a deny-all tool permission and an ID. The adapter checks the returned model, rejects tool parts and requests session deletion. Review provider billing before live consultations.
- Register a local stdio MCP server named accord in each client. Use the exact interpreter path as command, arguments like `["-B","C:/path/to/accord/harness/bridge.py","codex"]`, and set ACCORD_HUB_DATA explicitly in the MCP server environment. Replace the final role with claude or opencode for the corresponding client. Some launchers filter inherited environment variables. Start in the intended project directory.
- Use the same data path for every role on the same Windows account. For a supervised test run `& $py -B harness/hub.py serve` in a separate PowerShell window with that environment. The status tool can also start the listener on demand. Check that all three roles report the same PID. For optional user guidance see [INSTRUCTION.txt](INSTRUCTION.txt) and the [prompt hook](turn.py). Registration alone does not force clients to call the tools.
- With configured providers, check.py from this directory tests discovery and input rejection. Its optional --live switch sends synthetic requests and can incur usage. The live switch checks delivery only.

## Local data and boundaries

Keep local.json, roster.json, credentials, SQLite files, auth.bin, reports and logs private. Default state location when unset is .local/standup at the repository root. ACCORD_STUDY_DIR redirects the feedback and procedure stores for experiments. It does not isolate the hub or provider configuration. Set both paths for isolation.

Windows DPAPI protects event bodies and pipe messages for the current user. Other processes under that account can access them. The ledger seals event chains but cannot detect full database rollback. Provider histories have their own retention. The dispatcher executes trusted host commands. Never expose it as a public service or accept command configuration from a model.

This source package excludes private installation state, machine-specific monitoring jobs and historical project workloads. To disable a client, remove its MCP entry and optional hook. Preserve local state when upgrading.
