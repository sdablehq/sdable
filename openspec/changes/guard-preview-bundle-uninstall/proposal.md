# Preview 独立回收与单版本 Bundle 交付

## Why

版本纯化将 Bundle 从 2.2.1 调整为 0.1.0 并删除旧材料后，存量 Preview 仍引用旧版本，停止和删除在读取 manifest 时失败。当前的升级保留版本、使用中禁止卸载可以预防正常路径删除依赖，但不能提供材料已经缺失后的资源回收能力。

根因是运行归属与可删除 Bundle 材料的生命周期混在一起。此前将容器实例和专用清理器也交给 Host，又使从未安装 Web Preview 的 App 必须编译和打包 Swift Containerization。用户于 2026-10-03 确认收敛支持范围：Host 管理直接登记的进程组与私有运行目录，运行器用既有关闭能力级联清理内部资源；异常终止后未登记且脱离进程组的后代零残留不作为要求。正常升级仍仅在目标 Bundle 无受管运行占用时切换单一版本。

## What Changes

- **BREAKING**：Preview 的直接进程登记、身份核验、关闭通知、等待和私有目录回收由随 Host 交付的通用 owner 完成；停止已登记进程不加载 Bundle manifest、Node 入口、技术配置校验器或可选驱动。
- Bundle 继续拥有不透明配置、执行准备、连续 Setup/Start 上下文、readiness 及专属观察。容器和浏览器由所属运行器正常级联关闭；Host 删除容器身份请求、专用清理和 adapter 注入，不增加 Playwright 启动器、CDP 改造或后代登记机制。
- Web Swift 运行器与 Containerization 依赖仅随 Web Bundle 交付，其可写实例材料收进本次运行目录；共享镜像和内核缓存保持独立。基础 App 不再构建或包含 Web 专用 Swift 副本，Tauri Bundle 自有原生辅助程序保持原归属。
- **BREAKING**：目标 Bundle 被 Preview 或启动测试占用时禁用所有升级入口，并在升级按钮附近持续显示原因；Host 复用同一占用查询拒绝直接调用。用户先通过原入口停止并完成清理，之后才可升级。升级只验证并发布新版本、回收旧材料，不再承诺多版本长期共存或恢复旧版本运行。
- 发布前失败保留原安装；发布后旧材料回收失败保留新版为唯一活动版本和可重试的退役任务，不能静默回滚或报告全部完成。
- 升级与卸载都不替用户停止运行。清理未完成、使用锁冲突或占用无法确认时保持禁止；无关 Bundle 的独立运行不导致目标 Bundle 失去升级资格。
- 确认整组清理后，下一次显式 Preview start 可在同一 Attempt / Workspace 重新冻结当前 Service 配置及新 Bundle；不修改历史引用、Capture、Change 状态或 Human 决策，不自动重启。
- 精确登记支持的旧资源记录通过已有存储维护边界接入；缺少归属证据时明确保留待恢复，不按缺包、缺文件或旧 PID 猜测清理成功。

本轮按 2026-10-03 确认的最小运行边界实施。既有卸载与安装事务不在本轮重构范围；历史测试和方案记录保留原含义，不代表新边界已经验证。具体结果记录在本 Change 的实施验证文件中。

## Capabilities

### New Capabilities

无。复用已有能力域，不新增 Agent 概念或通用执行平台。

### Modified Capabilities

- `managed-component-delivery`：原子安装、唯一活动版本、升级占用拒绝及按钮旁说明、发布与退役恢复；复用 Host 权威的占用检查。
- `workspace-runtime`：资源回收脱离 Bundle，启动登记、崩溃恢复、跨实例隔离、平台资源清理与启动测试协调。
- `preview-runtime`：Bundle 缺失时仍能查询资源、停止与执行删除前回收，明确新启动和专属交互的不可用范围。
- `service-configuration`：协调修改 [既有冻结配置 delta](../clarify-preview-runtime-configuration/specs/service-configuration/spec.md)，由该 Change 继续独占这一 Requirement；本目录不复制同名差量。

## Impact

代码责任涉及 Preview 的 Host 生命周期、Service Bundle 调用、受管进程与平台适配器、Tilt 监督、Bundle Registry / publication、Settings 投影、存储维护和相关 Catalog 测试。具体边界、故障矩阵与来源见 [design.md](design.md)，关联 Change 的接线见 [integration.md](integration.md)。

- 不扩展至全部 Git / Agent 进程重构，不新增守护进程、后台版本 GC、通用插件框架或用户可编辑的清理脚本。
- 不把此次开发期版本纯化登记成普通降级，也不自动改写 2.2.1 的历史身份为 0.1.0。
- Current 保持当前已成立能力；本方案为 Proposed。实施任务见 [tasks.md](tasks.md)，逐 Scenario 验收见 [coverage.md](coverage.md)。
- SDable 自身仍处于外部工具辅助的工程准备边界。方案 commit、规格校验或测试不能代替 Human Definition 确认、Ready、Accept、合并或发布。
