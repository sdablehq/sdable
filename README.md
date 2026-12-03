![Sdable](docs/assets/readme-banner.png)

# Sdable

A local workspace for coding agents.

[简体中文](README.zh-CN.md)

> **Status: 0.1.0 source preview.** Sdable 0.1.0 is available as source only.
> There is no signed installer or official download yet. Build it from source
> to try the first-release workflow.

![Example Sdable Board for a note-taking app, with Changes in Draft, Running, Ready, and Done. One running Change needs attention, and two are ready to accept.](docs/assets/readme-board.png)

## What this preview covers

- **Confirmed Change definitions.** Keep the Human intent in the Description and
  the reviewed OpenSpec material in one Change.
- **Managed execution.** Run each Change in its own Git worktree with explicit
  workspace, attempt and recovery boundaries.
- **Work–review loops.** Hand work between worker and reviewer agent sessions
  over ACP.
- **Evidence and explicit Accept.** Bind Evidence to the exact Requirement and
  candidate basis, form Ready, and leave the final decision to the Human.
- **Agent choice.** Connect a supported coding agent through the shared ACP
  path.
- **No managed Preview in the first release.** The production App disables
  Preview delivery and publishing; Preview remains test-only material.

## Build from source

The source preview requires macOS on Apple Silicon, Node.js 24 or newer,
pnpm 11.5.0, a Rust toolchain with edition 2024 support, and the macOS build
tools. See [0.1.0 source preview and build](docs/public/source-preview.md) for
the environment, inputs, commands and expected artifacts.

## Project

[Documentation (Chinese)](docs/public/index.md) · [Contributing](CONTRIBUTING.md) ·
[Security](SECURITY.md) ·
[Issues](https://github.com/sdablehq/sdable/issues)

[Apache-2.0](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md) ·
[Trademarks](TRADEMARK.md)
