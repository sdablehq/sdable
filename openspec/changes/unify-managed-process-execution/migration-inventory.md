# 全量迁移清单

状态：2026-09-03 源码盘点及待实施清单，不表示当前正在运行的进程。按调用族而非命令参数组合计数；所有项完成并通过验收后才可宣称全迁。

## 产品运行时

| 调用族 | 已定位的入口 | 迁移与保留边界 | 关键验收 |
| --- | --- | --- | --- |
| Git 观察与材料 | `crates/sdable-core/src/git_material.rs`、`git_material/synchronization.rs`、Host `commands/change_git_observation.rs`、`draft_read_material.rs`、`legacy_draft_git_migration.rs` | 统一 git 启动和等待；保留观察/材料语义及历史调用的既有条件 | 慢查询下 UI 可用、输出失败不当作空仓库、只读查询不改变材料 |
| Git 写入与 Workspace | Core `project.rs`、`git_material.rs`、`git_material/integration.rs`、`git_material/synchronization.rs` | init/config/worktree/branch/add/write-tree/commit-tree/update-ref/reset/merge/rebase 全部接入；按 common-dir/ref/worktree 真实冲突调度 | 多工作树并发、引用竞争、围栏过期、完成后回执前崩溃 |
| Node 与 OpenSpec | Core `openspec/catalog_runtime.rs`、`filesystem.rs`、`change_materialization.rs`、`change_operations.rs` | 迁移 Node 探测及 init/new/status/instructions/show/validate/archive；删除独立探测等待器 | 精确选定 Node、不改变命令参数、超时/非零、Agent Definition 路径 |
| Agent 发现/登录/模型 | `agents/adapters.rs`、`agents/adapter_process.rs`、`agents/catalog/model_catalog.rs` | 登录 Shell、版本/help/auth/model probes 统一执行；Codex/Claude/Cursor/OpenCode 保留现有协议，dsh/Pi 不因迁移变成已支持会话 | 私有输出隔离、登录交接边界、模型探测失败、未支持 Provider 仍明确拒绝 |
| ACP 与 MCP 长连接 | `agent_runtime/acp_transport.rs`、`acp_profiles.rs`、`acp_host.rs`、`session_controller.rs`、`runtime/sdable-mcp-host.ts` | Node Connector 与直接 ACP 启动统一监督；原协议路由、会话权威和已协商取消复用 | 真实 Codex Turn、Stop/completion 竞态、共享 transport、MCP 子进程回收 |
| Connector 安装 | `src-tauri/src/agent_connectors.rs` | npm install、选定 Node 和固定版本保留；安装发布责任仍在 Connector 模块 | 成功、启动失败、网络超时、取消、临时目录清理、失败不覆盖已发布安装 |
| Web Preview Host | `src-tauri/src/preview_runtime.rs`、`runtime/preview-host/Sources/SDablePreviewHost/main.swift` | probe/images/pull-image/prepare/run 统一监督；容器内 Shell 经已有容器身份与关闭合约托管 | 就绪前失败、运行中退出、容器/Host 清理、镜像任务可取消 |
| Service setup/start | `commands/preview_runtime.rs`、`commands/attempt_runtime_lifecycle.rs`、`runtime/preview-tauri/provider.mjs` | 保留 setup_command/start_command/cwd/env；第一方 Shell 启动收敛到共享执行路径 | 排队/Starting 及时可见、依赖服务顺序、子进程树、退出时不再续跑 |
| Tilt engine 与 Service 监督 | `src-tauri/src/workspace_tilt.rs`；调用方 `commands/attempt_runtime_lifecycle.rs`、`commands/preview_runtime.rs`、`commands/preview_lifecycle.rs`、`commands/project_execution_stop.rs`、`commands/attempt_build_artifacts.rs` | 迁移 Tilt 引擎的启动、监督、观察、停止与 metrics；保留 Tiltfile 语义、owner 回执身份、孤儿恢复，以及"非本 Host 所有权即失败关闭、不自动重放"；删除 `stop_resource` 内的 `block_on` 与 `thread::sleep` 自旋 | 依赖服务顺序；停止不阻塞 runtime 线程；非本 Host 所有的会话不被终止；重启后孤儿恢复不误杀；Tilt 与其 worker 后代一并清理 |
| Web 自动化与浏览器 | `src-tauri/src/preview_provider.rs`、`preview_runtime.rs`、`scripts/preview-capture.mjs`、`preview-computer.mjs` | Node worker 统一监督；Playwright 管理的 Chromium 经适配器关闭验证，协议输出不混入日志 | capture 失败、持续 computer 交互、慢消费者、浏览器及 Node 一并清理 |
| Tauri 自动化与原生工具 | `src-tauri/src/preview_provider.rs`、`preview_bundle.rs`、`runtime/preview-tauri/provider.mjs`、`src-tauri/src/native_preview/runtime.rs` | node provider、xcodebuild 探测、ps、身份探测 swiftc 与 Host-owned Cua 启动迁移；Provider 第一方 spawn 路径删除 | present/capture/computer、工具链缺失、原生窗口归属、超时退出 |
| Bundle 下载 | `src-tauri/src/preview_bundle/delivery.rs` | curl 通过执行器；签名/hash/解包/原子发布仍由 Bundle 模块负责，Rust tar 解包不是外部命令 | 限流取消、超时、校验失败、日志上限、下载失败不发布 |
| 系统与进程工具 | `agents/adapter_process.rs`、`agents/turn_protocol/messages.rs`、`preview_runtime.rs`、`commands/project_semantics_registry.rs` | security/osascript/open/explorer/xdg-open/ps/kill 统一路径；平台信号 API 在执行器内部，避免 kill 命令排队死锁 | 凭据不泄露、不误杀用户 Terminal/Finder、身份不确定失败关闭 |

## 应用退出与既有能力复用

| 现有责任 | 入口 | 本次处理 |
| --- | --- | --- |
| 应用启动/事件 | `src-tauri/src/app_bootstrap.rs` | 增加应用退出拦截与单一协调对象，保留主窗口最小化及 Reopen |
| 项目停止围栏 | `src-tauri/src/commands/command_support.rs`、`project_execution_stop.rs` | 复用并扩展应用级准入；应用退出与项目 Stop All 协作，不能套两把互相等待的锁 |
| Agent 停止/释放 | `session_context.rs`、`agent_turn_execution.rs`、`agent_runtime/session_controller.rs` | 复用协议取消、等待收束和释放连接，覆盖所有 SessionSpace |
| Action/Projection | `src-tauri/src/control_plane/mod.rs`、`projection_events.rs`、`src/actions/subscriptions.ts` | 复用持久阶段和通知；补充跨 Host 重连，不增加 UI 状态权威 |
| 确认 UI | `src/components/ui/Dialog.tsx`、`ActionButton`、`src/features/projects/ProjectEntry.tsx` 的 Stop All 呈现 | 复用共享 primitive 和交互模式，在应用层新建统一退出弹窗，保留项目 Stop All 原用途 |

## 工程工具与间接依赖

- `scripts/package-tauri.mjs`、`stage-openspec.mjs`、`build-preview-web.mjs`、`stage-preview-tauri.mjs`、浏览器安装、测试与 `quality/run-test-plan.mjs` 等仍是外部开发工具。它们不依赖正在构建的 SDable；作为用户 Gate/Service 的子进程运行时，由该执行归属覆盖。
- `scripts/preview-record.mjs`、`serve-static.mjs` 等存在于 Preview 包中的资产，应在实施时核查实际生产入口；不可把“已打包”冒称“Host 正在调用”。若成为运行入口则必须接入，若仅供外部工具使用则注明消费者。
- Chromium、第三方 Connector/Provider 内部后代进程不是逐行可替换的第一方源码；以适配器关闭协议与真实资源验收约束，不能把最外层进程退出当作全部清理成功。
- shell 内用户命令与 Git hooks 可产生任意后代，程序名无法穷举。保留调用内容与权限边界，验收进程组/容器归属和逃逸失败语义。

## 零残留验收

1. 枚举 Rust `Command` 的构造、别名、包装器及 spawn/output/status/wait；Node child_process 的直接和封装调用；Swift Process/容器启动及平台 FFI。源码扫描只提供入口证据，不替代行为测试。
2. 合法启动边界限定为共享执行模块与按职责登记的平台/第三方适配器；登记需带生产者、消费者、范围、生命周期、失败、清理与真实验收，不允许宽泛目录例外。
3. 删除旧 `output_with_timeout`、独立 probe reader/wait loop、Provider 第一方 spawn 等被替换路径及所有调用方；不保留备用执行后端。
4. 检查旧后端专用配置、UI 状态副本、仅隐藏代码的 include/helper 和主线程 block_on；保留合法业务命令配置。
5. 每一调用族均记录成功、失败、取消/超时、适用的重启恢复，以及表面业务路径仍正确。没有完成全部调用族时不得勾选全迁完成。
