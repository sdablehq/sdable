## Why

用户更新 App 后，已知旧数据仍以 Legacy 启动错误和手动兼容维护同时出现；七个应用 Store 的内部升级计划又被逐个暴露给用户。当前 JSON 已有单写者与持久发布保护，问题在于业务状态分散、跨 Store 事务边界和启动准备顺序，而不是 JSON 文件数量本身。

本提案把应用与每个 Project 的持久化范围收敛，并由新 App 在业务初始化前自动完成有明确支持依据的数据准备。软件包更新由用户决定时机；已安装版本必需的、可无损执行的数据升级自动进行。

## What Changes

- 应用注册表、全局原则、Agent 与运行环境配置、偏好等进入一个应用 SQLite；每 Project 的 Authority、Session 和项目业务配置进入该 Project 独立的一个 SQLite。
- 同项目有关联不变量的修改共享一个事务；不可变资源、诊断日志、可重建缓存和最小引导文件保留对应文件协议。
- Host 在业务反序列化与后台执行前恢复未完成维护、检查实际格式、自动备份和升级已声明支持的旧数据，完成后继续同一次启动。
- 应用数据准备是全局门禁；Project 在首次打开或自动恢复激活前准备，单项目失败隔离，未打开及离线项目不无条件拖住其他项目。
- UI 复用单一 ProgressDialog 展示真实阶段，移除普通用户逐 Store 选择升级的入口。未知、未来版本、损坏和无法证明归属的数据仍阻塞对应范围。
- 保留来源身份、完整业务事实、备份、不可变迁移步骤及原请求恢复；布局切换加入实际可验证的旧程序拒写屏障。
- App 内下载完成后保留“更新并重启”，安装时机由用户决定。内部安装与商店/手动替换后的启动汇入同一数据准备入口。

## Capabilities

### New Capabilities

无新增用户领域概念或通用调度框架。

### Modified Capabilities

- project-data-isolation：应用库与项目库的范围、同项目事务及物理隔离。
- managed-json-persistence：收窄仍需 JSON 的持久化范围，保留发布和恢复约束。
- storage-compatibility：自动准入、范围化发布、旧版拒写和可恢复升级。
- project-management：业务前准备与完整打开体验已由 unify-project-opening-progress 收口并推广 Current，本 Change 不再重复提案。

App 更新已有 [app-update Current](../../specs/app-update/spec.md) 定义下载、验证及安装准入基线；新版统一业务前准备只修改已有 [add-macos-app-update delta](../add-macos-app-update/specs/app-update/spec.md)，本 Change 不重复声明。应用退出复用 [application-exit Current](../../specs/application-exit/spec.md) 与仍 active 的 [application-exit delta](../unify-managed-process-execution/specs/application-exit/spec.md)，仅在该 delta 中补未激活项目和业务状态建立前退出场景。`project-data-isolation` 与 `project-management` 也以 init 已推广的 Current 为基线，本 Change 只提出所列差量。原场景编号、剩余 Proposed 与 Current 回归依赖继续列在 [coverage.md](coverage.md)。

## Impact

涉及 Core 存储 owner、迁移执行器、Project 发布/移除；Host 启动、项目激活、设置、Session 与 Action 结清、更新退出；UI 启动壳与兼容维护；兼容性登记、writer 登记和测试清单。具体顺序见 [tasks.md](tasks.md)，完整取舍见 [design.md](design.md)。

最初提案阶段仅提出方案及差量，不修改业务代码或正式用户数据。后续实现与 2026-09-30 限定 Current 推广见下方收口说明；文档和工程提交不代表 Definition 确认、Ready、Human Accept、合并或发布。现有自举步骤仍为外部工具协调的 manual-governed 边界。

2026-09-30 限定收口：在统一打开体验的既有基线上，已验证存储行为完整推广至五份 Current，并同步 Catalog 与相应归档。当前 delta 只保留磁盘耗尽/占用、发布后同步未定、旧程序重开和持久中断四个更广证明场景；同名 MODIFIED Requirement 完整继承新的 Current。实际证据和边界见 [收口验证](closeout-verification.md)。

## 相关历史摘要方案协调（2026-10-05）

[refine-change-history-projection](../refine-change-history-projection/proposal.md) 明确拥有一次未对外展示历史基线清理及相邻版本步骤。本 Change 仅在“数据升级显式准入并在备份副本上完成”和“升级与恢复保持既有业务事实”两个重叠 Requirement 同步限定例外：清理必须来自专门 Change 的明确批准和精确范围，业务、决策源、命令及恢复事实、备份保持；该例外不成为普通自动升级的删除授权。本 Change 的其他 Scenario 与验收状态不因此改变，Current 未推广。
