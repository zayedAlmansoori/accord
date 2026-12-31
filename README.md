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

## Quickstart

### Linux

Linux supports the Rust dispatcher, gateway and protocol. The MCP advisor service requires Windows.

On Ubuntu or Debian, install the prerequisites.

```sh
sudo apt update
sudo apt install build-essential ca-certificates curl git
if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  . "$HOME/.cargo/env"
fi
```

Install the dispatcher and run the protocol check.

```sh
git clone https://github.com/zayedAlmansoori/accord.git
cd accord
cargo install --locked --path . --example accord-dispatch
sh setup.sh
```

Expected output: `Verified 65536 bytes with 33 bytes of framing`.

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
| [Harness](harness/) | MCP service for Codex, Claude Code and OpenCode on Windows |
| [Learning](learning/) | Offline experiments with saved lessons |

## How we tested

Across several projects, we compared versions built with and without Accord. Reviewers judged each pair without knowing which version used Accord.

Reviewers preferred the Accord version overall in every blind comparison. Across the projects, they noted a better feel, greater production readiness, fewer mistakes and more accurate results.

## Privacy

Live consultations send plans and results to configured providers and may incur charges. Keep secrets and private data out of prompts. [Data handling](harness/README.md#local-data-and-boundaries)

## Development

```sh
cargo test --workspace --locked
```

## Artwork

Melina in *Elden Ring* (FromSoftware and Bandai Namco), via [RPG Site](https://www.rpgsite.net/feature/12444-elden-ring-stats-attributes-max-level-explained). The screenshot belongs to its respective rights holders.
