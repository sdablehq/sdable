# 检查与下载拆分及 Current 收口验证

日期：2026-10-08。工程基线：`a98e2e9ae`，独立分支 `codex/app-update-check-and-current`。本记录区分执行、源码观察、历史证据与待验边界，不代表 Human Accept、合并或发布。

## 问题归集与修复边界

| 现象 | 最早可控边界与证据 | 本次处理 |
| --- | --- | --- |
| 点击下载才知道是否有新版，不能独立检查 | 原 `download_app_update` 在一个命令中调用 check 与 download，UI 只有一个动作 | 在既有 AppUpdate 内拆开元数据检查与候选下载；Tauri Update 对象由 Host 持有，UI 不提交 URL/签名/版本 |
| 重新检查可能覆盖更新阶段 | 检查、下载、安装原来共用 phase，无法表达下载中的独立检查 | AppUpdate 下的 discovery 模块单独持有检查状态与候选；下载固定本次候选，快照合并投影；包、安装错误和确认保持原 owner |
| Current 仍要求空闲下载后自动安装 | 现有 Host 只设置 ready，AppUpdatePanel 另行调用安装；active delta 已描述此行为 | 完整推广检查、下载和实际安装交互 Requirement；12 个原 Scenario 保留，新增 6 个，Catalog 仍用既有 Definition |
| 安装未定的 Proposed 比已核对边界更强 | `UpdateFence::drop` 调用 `finish_update` 恢复一般准入；下载/安装命令和恢复重启单独拒绝未定状态或活动工作 | 仅将已实现的更新命令门禁推广；原 Proposed 中“恢复正常入口前核验安装身份”保留。本次不扩展修复；若该入口包括全部业务，仍缺相应实现和证明 |

本轮为外部工具执行的 manual-governed 工作。没有新增 Agent 可调用模型、任务流程、持久字段或自动更新服务；实际 Agent 相关停止与连接生命周期继续由原 owner 负责。

## 已执行验证

Host 测试环境由现有 `prepareApplicationBuildContext(root, [])` 生成 test 配置；使用独立 worktree 的 Cargo target、锁定依赖及隔离临时目录。没有更改用户安装 App、更新源、正式公钥或用户数据。

| 命令或范围 | 实际结果 | 证明范围 |
| --- | --- | --- |
| `cargo test --offline --locked -p sdable-desktop --lib --no-default-features commands::app_update -- --test-threads=1` | 7 passed / 0 failed | 实际 Host 检查及下载函数、本机 HTTP 请求计数、临时签名包、重复检查去重、下载中检查、失败恢复、未定安装拒绝、相同错误身份及确认范围 |
| `cargo test --offline --locked -p sdable-desktop --lib --no-default-features control_plane::exit -- --test-threads=1` | 20 passed / 0 failed | 既有 Discussion/Change Turn 准入、退出取消不释放更新门禁、准备/停止及失败投影；真实 Core 注册，不冒称真实 Provider 执行 |
| `node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts app-update.spec.ts --workers 1` | 12 passed / 0 failed | 更新界面 IPC fixture：常驻检查、候选下载、无新版、检查错误恢复、下载/ready/安装未定时检查、取消、空闲安装及活动范围重新确认 |
| `node --test quality/cases/contracts/module-errors.test.ts apps/desktop/src/lib/applicationErrorResults.test.ts apps/desktop/src/lib/errorReporting.test.ts quality/cases/contracts/test-catalog.test.ts quality/cases/contracts/native-command-signatures.test.ts` | 35 passed / 0 failed | 错误目录 AST、错误消费和身份、检查期间后台轮询、Catalog 与 Current 文本一致、原生命令参数契约 |
| `node quality/checks/check-native-command-parity.ts` | 通过，182 commands / 186 typed calls | command 注册和调用参数接线 |
| `node quality/run-test-plan.ts typecheck --no-report` | 最终源码通过，1/1 | Catalog Run `2026-10-08T09-16-42-659Z-f7c50535` |
| `node quality/run-test-plan.ts source-size --no-report` | 通过，1/1 | Catalog Run `2026-10-08T09-17-28-703Z-5b1c96e0` |
| `node quality/run-test-plan.ts frontend-build --no-report` | 通过，1/1 | Catalog Run `2026-10-08T09-23-23-538Z-71cec935`；前端生产构建、产物边界及最终 chunk 大小 |
| OpenSpec `validate app-update --type spec --strict`、`validate add-macos-app-update --strict`、`validate unify-application-configuration --strict` | 三项通过 | Current 和两个相关 active Change 的结构有效 |

签名测试在临时目录生成密钥和 macOS bundle，真实请求更新元数据和包，验签后通过插件替换隔离 bundle；不使用正式密钥，不安装用户 App。HTTP 503、篡改字节、重复检查和恢复均实际执行。检查候选 100.0.0 不改变已在下载的 99.0.0，重新检查失败或返回无新版均保留已验证字节。浏览器使用本机 Chromium，420 × 720 截图已检查；证据只覆盖更新组件 fixture，不等于完整原生界面。

## 保留的失败与限制

- 首次浏览器装配因原 monorepo 导入及依赖查找路径失败，修正本测试文件的实际产品路径及 quality 依赖路径后通过；未修改无关测试。
- 第一轮 Host 编译中，新测试把内部 ScopedError 当成 command response 使用；改为经过实际 CommandError 序列化后验证同一诊断，随后 7 项通过。
- 初次 Catalog typecheck 因新测试直接读取 unknown 诊断字段失败，Run `2026-10-08T09-01-41-136Z-1ce7ac39` 保留为 failed；改为比较完整诊断 payload 后通过，没有放松产品断言。
- 编译保留基线的未使用导入/函数告警；未扩大到存储、Preview 或进程模块清理。
- 本轮没有真实原生窗口中的签名安装/重启、真实 Provider 后台工具收束、新版经所有更新渠道完成数据准备、正式签名/公证和公开 HTTPS 发布验收。既有原生/Agent 记录仅按原有来源与限制保留，未将 fixture、测试二进制或源码观察改称真实原生或 Agent 证明。
- 新版准备三个 Scenario、安装未定时恢复正常入口前的更强核验约束，以及统一构建配置的 updater 迁移继续保留 Proposed。

## 收口复核

使用现有 `projectScenarios`、`resolveTestSet` 对 app-update 检查：18 个 Current Scenario 均绑定既有 core 或 preview-browser Definition，缺失和过期覆盖均为 0；该绑定本身不替代上表的实际执行证据。原有 12 个 Scenario 全部保留，其中 9 个未修改场景正文逐项比对相同，另外 3 个更新到实际安装交互。剩余安装 delta 与完整 Current Requirement 逐字比较，仅多出尚未实现的恢复正常入口前核验约束。

已修改文档的 8 个内部链接目标均存在。暂存 diff 已审查，`git diff --cached --check` 通过；20 个暂存文件均属于本次实现、验证及 Spec 收口，工作树无未暂存修改。工程 commit 不推断 SDable 生命周期迁移或发布。

## 2026-10-08 init 合并复验

合并输入为本次实现提交 `d81532e5f` 与同期 init `77e22b085`。init 新增 Host 同步/异步执行边界；唯一文本冲突在更新集成测试文件头，合并同时保留其同步测试入口 Clippy 声明与本次生产 Host 测试说明、导入。更新生产逻辑、界面与 app-update Current 均与已独立 CR 的实现一致，没有新增产品语义。

合并后的实际复验：

- 更新 Host 测试 7/7、退出与更新准入测试 20/20、Node 契约与错误测试 35/35 通过。
- 原生命令接线通过：182 commands / 186 typed calls。
- Host 执行边界 Catalog 通过：`2026-10-08T09-44-45-579Z-76f8b537`。
- 类型检查 Catalog 通过：`2026-10-08T09-50-27-484Z-d7e9f6c0`。
- 文件大小 Catalog 通过：`2026-10-08T09-51-21-670Z-7793627b`。
- app-update Current、add-macos-app-update、unify-application-configuration 和 enforce-host-execution-boundaries 的严格校验通过。
- 前端源码未因本次合并改变，沿用上表已有浏览器与生产构建证据，不记为本轮重新执行。

保留一次验证调度失败：Run `2026-10-08T09-45-08-368Z-0ee88f15` 在类型检查实际执行前等待 Catalog 的同一 coordinator 写租约超过 60 秒，记录为 failed/incomplete。Host 检查释放租约后，串行重试通过；没有调整门禁、断言或产品实现。合并前再次确认 init 仍为 `77e22b085` 且工作树干净。工程合并不改变上文原生、Provider 与正式发布的证据边界。
