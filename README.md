<p align="center"><img src="docs/assets/readme-banner.png" alt="Sdable" width="100%"></p>

<p align="center"><strong>A local workspace for coding agents.</strong></p>

<p align="center">Connect agents through ACP. Each change runs in its own Git worktree. You review the evidence and decide what to accept.</p>

<p align="center">0.x preview · English / <a href="README.zh-CN.md">简体中文</a></p>

<p align="center"><img src="docs/assets/readme-board.png" alt="Sdable board showing changes to a note-taking app grouped by execution and review status" width="100%"></p>

## Build from source

macOS (Apple Silicon) · Node.js 24+ · pnpm 11.5.0 · Rust with edition 2024 support · Xcode Command Line Tools

```sh
pnpm setup
pnpm package:app
```

The build produces `target/release/bundle/macos/Sdable.app`. [Build guide (Chinese)](docs/public/source-preview.md)

[Documentation (Chinese)](docs/public/index.md) · [Contributing](CONTRIBUTING.md) · [Issues](https://github.com/sdablehq/sdable/issues) · [Apache-2.0](LICENSE)
