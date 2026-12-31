<p align="center">
  <img src="docs/melina.jpg" alt="I offer you an accord." width="86%">
</p>

<h1 align="center">Accord</h1>

<p align="center"><strong>One agent builds. Others challenge the plan. The team learns from the outcome.</strong></p>

<p align="center">
  <a href="#quickstart">Quickstart</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="protocol/README.md">Protocol</a> ·
  <a href="harness/README.md">Advisor setup</a> ·
  <a href="#privacy">Privacy</a>
</p>

Accord gives coding agents a way to ask for a second opinion, decide which advice to use, and record what happened when they tested it. The agent doing the work keeps control of your files.

**7 alpha** · Rust protocol and gateway · Windows advisory harness · MCP

## Quickstart

**Start without an AI agent.** No accounts or API keys are needed for the demo. Setup uses the network to download missing packages. The demo runs locally.

### Windows

1. [Download the source ZIP](https://github.com/zayedAlmansoori/accord/archive/refs/heads/main.zip) and extract it to a folder you plan to keep.
2. Double-click **setup.cmd**. Review any Windows installation prompts.
3. Look for **Ready**. Setup verifies a 64 KiB transfer and checks that three test clients can use one local advisor service.

Setup uses WinGet for missing Rust, Visual Studio C++ Build Tools and Python 3.12. The C++ workload can take several gigabytes. Setup builds the dispatcher, installs Python packages in an isolated environment and writes local settings under <code>%LOCALAPPDATA%\AccordAlpha</code>. Rerunning it preserves your existing settings.

For a smaller demo, run <code>.\setup.cmd -DemoOnly</code> in PowerShell. To skip automatic system package installation, run <code>.\setup.ps1</code>. If WinGet is unavailable, install the missing prerequisite named in the error, open a new terminal and retry.

**Going live is optional.** See [Connect your clients](harness/README.md#connect-your-clients) to review the generated server settings, sign in to providers and enable advisors. Setup never starts a paid consultation.

### Protocol only

With [Rust and Cargo](https://rustup.rs/) installed, try the protocol from the extracted directory.

~~~sh
sh setup.sh
~~~

The demo sends a job, transfers a binary packet and verifies the reply. The full advisor service uses Windows APIs. The protocol targets Windows and Linux. Native macOS operation is unverified.

## How it works

Imagine an agent adding retries to a file uploader. A second agent asks what happens if the server stores a file and the response gets lost.

1. **Consult.** The worker shares a short, sanitized plan. Advisors respond independently.
2. **Decide.** The worker accepts, changes, rejects or defers each suggestion.
3. **Test.** The worker simulates the lost response and checks whether the retry creates a duplicate.
4. **Report.** Advisors see the outcome and can challenge the result.
5. **Remember.** The worker saves a scoped lesson for the next upload task.

## Use the pieces separately

| Component | Purpose |
| --- | --- |
| [Protocol](protocol/) | Exchange messages, binary payloads and receipts between trusted adapters. |
| [Gateway](gateway/) | Run a worker under a negotiated [adapter contract](protocol/ACK.md). |
| [Harness](harness/) | Connect coding clients through MCP and manage consultations, decisions and follow-up. |
| [Learning](learning/) | Explore how prior outcomes influence later work using offline experiments. |

## Privacy

Live consultations send proposals and outcomes to the providers you configure. Review what leaves your machine. Keep secrets, personal data, raw logs and private files out of prompts. Automated screening can miss sensitive content.

Keep configuration and stored lessons outside the checkout. Use local examples for sensitive work. Provider calls may use quota.

## Development

~~~sh
cargo test --workspace --locked
~~~

The [protocol guide](protocol/README.md) covers the trust boundary. The [harness guide](harness/README.md) covers the Windows broker, Python dependencies and local configuration.

## Artwork

Melina in *Elden Ring* (FromSoftware and Bandai Namco), via [RPG Site](https://www.rpgsite.net/feature/12444-elden-ring-stats-attributes-max-level-explained). The screenshot belongs to its respective rights holders.
