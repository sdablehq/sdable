![Sdable](docs/assets/readme-banner.png)

# Sdable

与编程 Agent 协作的本地工作区。

[English](README.md)

> **状态：0.1.0 源码预览版。** Sdable 0.1.0 仅以源码形式提供，尚无签名安装包或正式下载。
> 如需试用首版工作流，请从源码构建。

![笔记应用的中文 Sdable 看板。「合并离线修改」正在等待答复，两项变更可供验收，右侧列出相关讨论。](docs/assets/readme-board-zh-CN.png)

## 本次预览包含

- **已确认的 Change 方案。** 在同一个 Change 中保留 Human 的 Description 意图和经审阅的 OpenSpec 材料。
- **托管执行。** 每个 Change 在自己的 Git worktree 中运行，并保留明确的工作区、执行与恢复边界。
- **工作–审查循环。** 执行与审查 Agent 会话通过 ACP 交接。
- **证据与显式验收。** Evidence 绑定到精确的 Requirement 与候选依据，形成 Ready，最终决定仍由 Human 作出。
- **选择 Agent。** 通过共享 ACP 通路接入受支持的编程 Agent。
- **首版不提供受管 Preview。** 生产 App 停用 Preview 的交付与发布；Preview 仍只作为测试材料。

## 从源码构建

源码预览需要 Apple Silicon macOS、Node.js 24 或更新版本、pnpm 11.5.0、支持 edition 2024 的 Rust 工具链以及 macOS 构建工具。
环境、可取得的输入、命令和预期产物见 [0.1.0 源码预览与构建](docs/public/source-preview.md)。

## 项目

[文档](docs/public/index.md) · [贡献](CONTRIBUTING.md) · [安全](SECURITY.md) ·
[Issues](https://github.com/sdablehq/sdable/issues)

[Apache-2.0](LICENSE) · [第三方声明](THIRD_PARTY_NOTICES.md) · [商标](TRADEMARK.md)
