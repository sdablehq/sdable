# ![Sdable](docs/assets/sdable.svg)

<p align="center">
  <strong>A local workspace for coding agents on macOS.</strong><br>
  Run agents in parallel worktrees. Trace each review to a requirement, a revision, and its evidence.
</p>

<p align="center">
  <a href="https://github.com/sdablehq/sdable/releases/latest">Download for macOS</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="#agents">Agents</a> ·
  <a href="docs/public/en-US/index.md">Docs</a> ·
  <a href="VISION.md">Vision</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

![The Fieldnotes board with two changes running, one waiting for input, and two ready for acceptance](docs/assets/readme-board.png)

> Screenshots use the Fieldnotes sample project. See the [App changelog](apps/desktop/CHANGELOG.md) for version details.

## Parallel development

`Draft` → `Active` → `Ready` → `Done`

- **Isolated worktrees.** Each change runs in its own Git worktree. The board shows progress, open questions, and review results by requirement.
- **Managed mode.** Mark drafts for automatic execution and set separate limits for running and blocked tasks. When a task needs your input, it can move to a free blocked slot so another change can start.
- **Acceptance.** A change can reach `Ready` with unverified requirements. Accept the current revision or send it back with feedback on a specific requirement.

## Sessions and spaces

Branch a conversation to investigate separate questions. Each branch links back to its origin and keeps its own follow-up messages.

Group related sessions, experiments, and changes in a space. Record findings and decisions in the shared activity feed so other agents can look up what you agreed on and why.

![A space with two conversation branches, shared decisions, and experiments for editor layout and keyboard navigation](docs/assets/readme-space.png)

## Interactive prototypes

Run a prototype in an isolated workspace. Mark an area and attach a comment directly to the preview. Open the working copy alongside a saved snapshot to compare how the two versions behave.

![The editable prototype on the left and a saved snapshot of the distraction-free editor on the right](docs/assets/readme-snapshot.png)

<details>
<summary>See a prototype annotation</summary>

![An annotation asking the agent to hide the notebook name in focus mode](docs/assets/readme-prototype.png)

</details>

Several changes can reference the same snapshot. Select snapshots when creating a draft, then check which requirements refer to each snapshot when confirming the definition. Later edits to the working copy leave those references intact.

## Requirements and evidence

Give each requirement its own scenarios and reference snapshots. An independent reviewer agent checks the code revision and supporting evidence, then marks each requirement **Approved**, **Not approved**, or **Unverified**.

![Expanded evidence for Escape, with cursor restoration still unverified](docs/assets/readme-review.png)

The test confirms that pressing `Esc` brings back the sidebar and toolbar. It never compares the cursor position before and after, so the third requirement stays **Unverified**.

<details>
<summary>See the three focus mode requirements, scenarios, and references</summary>

![Three focus mode requirements with scenarios and references](docs/assets/readme-plan.png)

</details>

Each review stays tied to the revision and evidence it evaluated. After rework, the previous result remains in the history and the new revision gets its own review.

## Agents

| Agent | Connection | Capabilities |
| --- | --- | --- |
| [Codex](openspec/specs/agent-collaboration/provider-codex/spec.md) | ACP | Send follow-up instructions while a task runs, where supported |
| [Claude Code](openspec/specs/agent-collaboration/provider-claude/spec.md) | ACP | Select a model and reasoning effort before the first message |
| [OpenCode](openspec/specs/agent-collaboration/provider-opencode/spec.md) | ACP | Use locally configured models and provider-specific options |
| [Cursor](openspec/specs/agent-collaboration/provider-cursor/spec.md) | Local SDK · Experimental | Model and parameter availability depends on SDK and account access |

Available options depend on the installed version, authentication, and capabilities reported by the connection. See [agent capabilities and verification results](docs/public/en-US/agent-capabilities/overview.md).

## Install and update

On an Apple Silicon Mac, download the signed, Apple-notarized DMG from the [latest release](https://github.com/sdablehq/sdable/releases/latest). Open it and drag Sdable into Applications. Install 0.2.3 or later manually once. Use Settings → About to review, download and install subsequent updates when you are ready to restart. **Back up your project data before opening a project from 0.1.0.** See [installation, backups and rollback](docs/public/en-US/install.md).

### Desktop support

| Target | Availability | Checks |
| --- | --- | --- |
| macOS on Apple silicon | Released | Use the signed download above. The migration branch also runs the shared contracts. |
| Windows x64 | Development branch only | Native host build, storage, managed Git and process tests. Signed installation, upgrades and authenticated agent workflows are pending. |

On this development branch, local Web services on Windows require Node.js and POSIX scripts require Git Bash. Use a disposable project. Isolated containers and native desktop control remain unavailable on Windows. See the [acceptance checklist](openspec/changes/support-windows-macos/remaining.md).

## Build from source

Requires an Apple Silicon Mac, Xcode Command Line Tools, Node.js 24+, pnpm 11.5.0, and a stable Rust toolchain with 2024 edition support. Run these commands from the repository root.

```sh
pnpm setup
pnpm package:app
open target/release/bundle/macos/Sdable.app
```

Open a local Git project and follow the guide to connect an agent. Start a session to explore an idea or create a draft directly on the board.

## Development

| Directory | Contents |
| --- | --- |
| [`apps/desktop/src`](apps/desktop/src) | React and TypeScript desktop UI |
| [`apps/desktop/host`](apps/desktop/host) | Tauri host, agent connections, and local processes |
| [`crates/sdable-core`](crates/sdable-core) | Rust core, change lifecycle, and acceptance evidence |
| [`openspec/specs`](openspec/specs) | Behavior specifications and scenarios |
| [`quality`](quality) | Test cases and checks |

```sh
pnpm dev                 # Start the frontend development server
pnpm typecheck           # Check types
pnpm test:fast           # Run the fast test suite
pnpm check:architecture  # Check module dependency boundaries
```

[Development guide](docs/development.md) · [Architecture decisions](docs/adr/index.md) · [Test workbench](docs/public/en-US/testing-workbench.md) · [Contributing](CONTRIBUTING.md) · [Issues](https://github.com/sdablehq/sdable/issues) · [Security](SECURITY.md)

## License

[Apache-2.0](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md)
