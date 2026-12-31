# 主动通知验证记录

## 已验证

- 桌面 Host 目标回归共 66 项通过。[通知测试](../../../apps/desktop/host/src/agent_runtime/notifications/tests.rs)覆盖自然轮时机、慢查询超时后重试、派发身份、重复与迟到请求。[ACP Host](../../../apps/desktop/host/src/agent_runtime/acp_host/turn_supplement_tests.rs)使用测试连接发起回合内请求并验证下一轮没有继承，同时验证取消无需等待慢查询。另覆盖停止确认、同一连接中的并发会话和 ACP 工作线程收束。
- 基于 dev 的 0eb650c4a 追加 Core 回归，33 项通过，覆盖想法来源、手动笔记、消息修订及项目数据库升级。Host 中另有一项默认忽略的升级用例需要独立的真实项目数据库副本，本轮未运行。
- [Observer](../../../apps/desktop/host/src/agent_runtime/session_controller/history/local/tests.rs) 使用项目存储和会话重开，先发过期代次的回执，再发当前代次回执，验证只有后者清除待复核批次。另覆盖观察来源、修订、复核上下文和重试。
- [工作区测试](../../../apps/desktop/host/src/commands/session/workspace/tests.rs)使用临时真实 Git 仓库，覆盖非 main 目标、重复创建、两会话隔离、保留未提交编辑、连续推进合并、无关分支、脱离分支、替换分支、相似名称的引用、目标历史改写、查询工具的写入声明、后台通知与写入锁共存、快进合入及下一段工作。工具可见范围由 [SessionFeature 测试](../../../apps/desktop/host/src/agent_runtime/capabilities/session_features/tests.rs)核对。
- ACP Sidecar 共 8 个文件、56 项通过。[通知适配器](../../../apps/desktop/sidecars/acp/notifications.vitest.test.ts)覆盖无通道、超时后恢复、当前会话与子 Agent 隔离、取消、重复、迟到响应、受管 Hook 识别。[Bridge 集成测试](../../../apps/desktop/sidecars/acp/bridge.vitest.test.ts)覆盖关闭会话时仍有通知请求在途的情况。Bridge 及新增测试的 TypeScript 严格检查、桌面 Sidecar 打包、工具类型生成、质量源码边界、OpenSpec 严格校验及差异空白检查通过。
- 本机使用新 Bridge 源码及真实 Codex 与 Claude Code 分别完成一次静默实验。实验脚本代替 Host 回应通知请求，从临时 Git 仓库取得新版本。原生 Shell 结束后两家各回查一次，答复仅为 PASS。空闲时均没有主动回查，下一自然轮各回查一次，答复仅为 42。实验使用的合成工具和测试订阅端独立于应用运行时。

## 适用范围

Host 与真实 CLI 分段验证，尚未在同一个桌面实例中从真实对话逐步走完创建工作树、第二个会话推进目标、回查与合入。没有测试 Windows、长会话压缩、多设备接续或长时间并发。macOS 测试链接器报告大型测试二进制的异常展开表尺寸警告，未影响测试运行。

当前工具依赖有初始提交且检出本地分支的仓库。目标历史不再包含已观察版本时保留原绑定。仅在可核实工作区新提交全部进入目标历史且目录干净时，由工具查询结束绑定。不从压缩合并或文件相似推断已采纳，不自动清理目录。主动通知按回合机会检查，无工具的推理阶段需等待下次机会。

## 复核入口

使用应用测试配置运行 `cargo test -p sdable-desktop -p sdable-core --lib -- session_features:: session_workspace:: notifications:: history::local::tests:: turn_supplement_tests:: commands::ideas:: acp_host::timeout_tests:: acp_process::workers:: session::history::ideas:: project_storage::database::upgrade:: project_data::upgrade::copy_tests:: --test-threads=4`。在仓库根目录运行 `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts apps/desktop/sidecars/acp` 及 `node quality/checks/check-quality-boundary.ts`。
