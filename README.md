<p align="center">
  <img src="docs/melina.jpg" alt="I offer you an accord." width="86%">
</p>

<h1 align="center">Accord</h1>

<p align="center"><strong>Peer review and shared memory for coding agents.</strong></p>

<p align="center">
  <a href="#quickstart">Quickstart</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="protocol/README.md">Protocol</a> ·
  <a href="harness/README.md">Advisor setup</a> ·
  <a href="#privacy">Privacy</a>
</p>

## Why Accord?

I tested the same prompt with Claude alone, Codex alone, and several teams of agents. **The quality was the same across every setup.** Splitting tasks and passing fixes back and forth used about 30% more tokens.

The first time I saw better results was when I stopped dividing up the work. In Accord, one agent owns the task. The others review its plan and suggest changes. The lead agent tests those suggestions and shares what worked.

Of all the multi-agent setups I tested, this one delivered the best work and used the fewest tokens.

## Quickstart

### Linux

On Ubuntu or Debian, install the prerequisites.

```sh
sudo apt update
sudo apt install build-essential ca-certificates curl git python3-venv
if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  . "$HOME/.cargo/env"
fi
```

Install Accord.

```sh
git clone https://github.com/zayedAlmansoori/accord.git
cd accord
sh setup.sh --advisors
```

When **Ready** appears, [connect your clients](harness/README.md#connect-your-clients).

[Linux setup options](harness/README.md#linux-setup)

### Windows

1. [Download the ZIP](https://github.com/zayedAlmansoori/accord/archive/refs/heads/main.zip) and extract it.
2. Double-click **setup.cmd**. Approve the installation prompts.
3. When **Ready** appears, [connect your clients](harness/README.md#connect-your-clients).

[Setup options and troubleshooting](harness/README.md#windows-setup)

## How it works

One agent shares a plan with two independent advisors. It chooses which suggestions to apply, tests the changes, then shares the results and saves a lesson for the next task.

| Component | Purpose |
| --- | --- |
| [Protocol](protocol/) | Messages, binary transfers and receipts |
| [Gateway](gateway/) | Worker execution and [adapter negotiation](protocol/ACK.md) |
| [Harness](harness/) | MCP service for Codex, Claude Code and OpenCode on Linux and Windows |
| [Learning](learning/) | Offline experiments with saved lessons |

## How we tested

Across several projects, we compared versions built with and without Accord. Reviewers judged each pair without knowing which version used Accord.

Reviewers preferred the Accord version overall in every blind comparison. Across the projects, they noted a better feel, greater production readiness, fewer mistakes and more accurate results.

**Try it on your own work.** Give the same agent the same prompt in two fresh copies of a project, once alone and once with Accord. Run the same checks, compare the results without labels, and count every agent’s tokens, including any fixes.

## Privacy

Live consultations send plans and results to configured providers and may incur charges. Keep secrets and private data out of prompts. [Data handling](harness/README.md#local-data-and-boundaries)

## Development

```sh
cargo test --workspace --locked
```

## Artwork

Melina in *Elden Ring* (FromSoftware and Bandai Namco), via [RPG Site](https://www.rpgsite.net/feature/12444-elden-ring-stats-attributes-max-level-explained). The screenshot belongs to its respective rights holders.
