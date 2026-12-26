# ![Sdable](docs/assets/sdable.svg)

<p align="center">
  <strong>面向编程 Agent 的本地工作区 · macOS</strong><br>
  并行探索方案，在独立的 Git worktree 中实现变更，逐个核对验收项和证据。
</p>

<p align="center">
  <a href="https://github.com/sdablehq/sdable/releases/latest">下载 macOS 版</a> ·
  <a href="#从源码构建">从源码构建</a> ·
  <a href="#接入-agent">接入 Agent</a> ·
  <a href="docs/public/index.md">文档</a> ·
  <a href="VISION.md">愿景</a> ·
  <a href="README.md">English</a>
</p>

![Fieldnotes 交付看板。两项变更正在执行，一项等待答复，两项待验收](docs/assets/readme-board-zh-CN.png)

> 截图使用示例项目 Fieldnotes，功能以[当前版本说明](apps/desktop/CHANGELOG.md)为准。

## 并行开发

`Draft` → `Active` → `Ready` → `Done`

- **独立工作区**　每项变更在自己的 Git worktree 中运行。看板集中显示执行进度、待答复的问题和各验收项的复核结果。
- **托管模式**　标记可自动启动的草稿，分别设置执行和阻塞上限。任务等待答复时，可转入空闲的阻塞位，让下一项变更先跑。
- **验收**　`Ready` 表示可以验收，仍可能有未验证的验收项。你可以接受当前版本，也可以针对某个验收项反馈，发回修改。

## 会话与空间

从同一段讨论分叉，分别研究不同问题。每条分支保留来源，后续讨论互不干扰。

把相关会话、尝试和变更放进同一个空间。把发现和约定写入公共记录，其他 Agent 可以查阅当时的讨论和决策依据。

![专注模式空间中的会话分支、公共记录和两个并行尝试](docs/assets/readme-space-zh-CN.png)

## 交互原型与定稿

在隔离的工作区里运行原型，直接圈选界面元素，附上修改意见。并排打开工作稿和定稿，实际操作两版原型，对比交互差异。

![左侧是可继续修改的工作稿，右侧是已定稿的无干扰编辑器](docs/assets/readme-snapshot-zh-CN.png)

<details>
<summary>查看原型批注</summary>

![在原型中圈选笔记本名称，标注专注模式下应隐藏的内容](docs/assets/readme-prototype-zh-CN.png)

</details>

一份定稿可以供多项变更引用。创建变更时可以在「参考材料」中选择定稿。确认定义时，逐项核对哪些验收项需要对照这份定稿。后续修改工作稿不会改变已引用的版本。

## 验收项与复核证据

每个验收项可以单独指定验收场景，关联一份或多份定稿。独立的复核 Agent 对照代码版本和证据，逐项给出「已通过」「未通过」或「未验证」的结论。

![按 Esc 退出的测试证据已展开，恢复光标位置仍未验证](docs/assets/readme-review-zh-CN.png)

按 `Esc` 后，侧栏和工具栏都恢复了。测试确认了编辑器已退出专注模式，但没有比较退出前后的光标位置。第三个验收项因此仍是「未验证」。

<details>
<summary>查看「专注模式」的三个验收项、验收场景和原稿引用</summary>

![专注模式的三个验收项及其场景和原稿引用](docs/assets/readme-plan-zh-CN.png)

</details>

复核结论绑定到当时的代码版本和证据。返工后仍能查阅旧结论，新版本需要重新核对。

## 接入 Agent

| Agent | 接入方式 | 能力 |
| --- | --- | --- |
| [Codex](openspec/specs/agent-collaboration/provider-codex/spec.md) | ACP | 连接支持时，可在执行中追加指令 |
| [Claude Code](openspec/specs/agent-collaboration/provider-claude/spec.md) | ACP | 发送首条消息前即可选择模型和推理强度 |
| [OpenCode](openspec/specs/agent-collaboration/provider-opencode/spec.md) | ACP | 读取本地配置的模型和服务商提供的参数选项 |
| [Cursor](openspec/specs/agent-collaboration/provider-cursor/spec.md) | 本地 SDK · 实验性 | 模型与参数取决于 SDK 和账号权限 |

可用能力取决于本机版本、登录状态和连接实际声明的选项。详见 [Agent 能力与验证记录](docs/public/agent-capabilities/overview.md)。

## 安装与升级

在 Apple Silicon Mac 上下载[最新正式版](https://github.com/sdablehq/sdable/releases/latest)的 DMG，打开镜像，将 Sdable 拖入「应用程序」。安装包已签名并通过 Apple 公证。旧版用户请先手动安装 0.2.3 或更高版本。此后可在「设置 → 关于」查看新版说明、下载更新并选择重启时间。**从 0.1.0 升级时，请在首次打开旧项目之前备份项目数据。** 详见[安装、备份与回退](docs/public/install.md)。

### 桌面支持范围

| 目标 | 可用状态 | 验证范围 |
| --- | --- | --- |
| Apple 芯片的 macOS | 已发布 | 使用上方签名安装包。迁移分支另外运行双端共同场景。 |
| Windows x64 | 仅开发分支 | 已验证宿主构建、存储、受管 Git 和进程场景。签名安装、升级和真实 Agent 登录流程待验收。 |

在开发分支上，Windows 本机 Web 服务使用 Node.js，执行 POSIX 脚本还需 Git Bash。请使用可丢弃的测试项目。隔离容器和原生桌面自动化未在 Windows 开放。详见[逐项验证范围](openspec/changes/support-windows-macos/remaining.md)。

## 从源码构建

需要 Apple Silicon Mac、Xcode Command Line Tools、Node.js 24+、pnpm 11.5.0 和支持 Rust 2024 edition 的稳定工具链。以下命令在仓库根目录执行。

```sh
pnpm setup
pnpm package:app
open target/release/bundle/macos/Sdable.app
```

打开本地 Git 项目，再按引导配置 Agent。可以从新建会话开始探索，也可以直接在交付看板上创建草稿。

## 开发

| 目录 | 内容 |
| --- | --- |
| [`apps/desktop/src`](apps/desktop/src) | React 与 TypeScript 桌面界面 |
| [`apps/desktop/host`](apps/desktop/host) | Tauri 宿主、Agent 连接与本地进程 |
| [`crates/sdable-core`](crates/sdable-core) | Rust 核心、变更生命周期与验收证据 |
| [`openspec/specs`](openspec/specs) | 行为规范与场景 |
| [`quality`](quality) | 测试用例与检查工具 |

```sh
pnpm dev                 # 启动前端开发服务器
pnpm typecheck           # 类型检查
pnpm test:fast           # 快速测试
pnpm check:architecture  # 检查模块依赖边界
```

[开发与构建](docs/development.md) · [架构决策](docs/adr/index.md) · [测试工作台](docs/public/testing-workbench.md) · [参与贡献](CONTRIBUTING.zh-CN.md) · [问题反馈](https://github.com/sdablehq/sdable/issues) · [安全](SECURITY.md)

## 许可

[Apache-2.0](LICENSE) · [第三方声明](THIRD_PARTY_NOTICES.md)
