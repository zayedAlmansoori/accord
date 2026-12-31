<p align="center">
  <img src="docs/melina.jpg" alt="I offer you an accord." width="86%">
</p>

<h1 align="center">Accord <sup>7 alpha</sup></h1>

<p align="center"><strong>Peer review and shared memory for coding agents.</strong></p>

<p align="center">
  <a href="#quickstart">Quickstart</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="protocol/README.md">Protocol</a> ·
  <a href="harness/README.md">Advisor setup</a> ·
  <a href="#privacy">Privacy</a>
</p>

## Quickstart

### Windows

1. [Download the ZIP](https://github.com/zayedAlmansoori/accord/archive/refs/heads/main.zip) and extract it.
2. Double-click **setup.cmd**. Approve the installation prompts.
3. When **Ready** appears, [connect your clients](harness/README.md#connect-your-clients).

[Setup options and troubleshooting](harness/README.md#windows-setup)

### Protocol only

Install [Rust](https://rustup.rs/) and run the demo from the repository root.

```sh
sh setup.sh
```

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
