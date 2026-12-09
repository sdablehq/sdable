<p align="center"><img src="docs/assets/readme-banner.png" alt="Sdable" width="100%"></p>

<p align="center"><strong>编程 Agent 的本地工作区。</strong></p>

<p align="center">通过 ACP 接入 Agent。每项变更在独立的 Git worktree 中执行，由你审阅证据并验收。</p>

<p align="center">0.x 预览版 · 简体中文 / <a href="README.md">English</a></p>

<p align="center"><img src="docs/assets/readme-board-zh-CN.png" alt="Sdable 看板：笔记应用中的变更按执行和验收状态排列" width="100%"></p>

## 从源码构建

macOS（Apple Silicon）· Node.js 24+ · pnpm 11.5.0 · 支持 edition 2024 的 Rust 工具链 · Xcode Command Line Tools

```sh
pnpm setup
pnpm package:app
```

产物：`target/release/bundle/macos/Sdable.app`。[构建指南](docs/public/source-preview.md)

[文档](docs/public/index.md) · [贡献](CONTRIBUTING.md) · [Issues](https://github.com/sdablehq/sdable/issues) · [Apache-2.0](LICENSE)
