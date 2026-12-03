> 2026-10-15 部分推广记录：“显式运行采纳选择与资源替换保持一致”完整 Requirement（5 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

# Scenario coverage

本 Change 的 15 个 Proposed Scenario 由下表逐项追踪；Current Catalog 关联保留。自动执行、源码复审与实机结果分别记录，不从测试文件存在推断执行通过。实际命令及限制见 [verification.md](verification.md)，独立问题与修复见 [review.md](review.md)。

## 证明入口

- C1：`crates/sdable-core/src/change_runtime_state/cleanup_capability_tests.rs`，权限、执行中编辑及拒绝；所属模块本次实际执行 3 项通过。
- C2：`crates/sdable-core/src/runtime/preview_configuration/tests.rs`，快照替换、依赖、清理前拒绝、后续选择保持、普通 Preview 与选择修订；本次实际执行 6 项通过。
- H1：`apps/desktop/host/src/commands/preview_agent_session/tests.rs`，当前 B/历史 A 与旧 Viewer lease 释放。新增回归已交付，未编译、未执行；环境阻塞单列于验证记录。
- H2：`apps/desktop/host/src/commands/service_configuration/tests.rs`，真实 Bundle resolver 生产者与捕获 Node 调用。新增回归已交付，未编译、未执行；环境阻塞单列于验证记录。
- U1：`quality/cases/preview/runtime-configuration.spec.ts`，真实组件的浏览器 fixture；覆盖服务选择、只读权限、读取失败、保存冲突与迟到响应隔离；展示精简后的执行结果见 verification.md，不代表原生 App。
- R：两位独立上下文 reviewer 的有边界源码/Spec 审查；后端确认的问题已修复并复审关闭，不代替执行证据。

| Scenario | 已有证明 | 保留的验证边界 |
| --- | --- | --- |
| Running 保存下一次选择 | C1、U1；Host 复用 Core decision 和 Runtime owner CAS，R | 原生 App 执行中的真实 Agent |
| 不可编辑阶段和关系异常 | C1、U1、R；Ready/Done/Cancelled 保持可读 | 真实 Host 跨阶段并发 |
| 显式取消全部服务 | C2、U1；显式空集合不回填默认 | 实机旧资源继续运行的观察 |
| 首次或再次运行采纳一次输入 | C2、H2、R；capture/qualify/plan/start 传同一输入，含 selection revision | Host 真实启动链与 Bundle 执行 |
| 启动过程中修改下一次选择 | C2 验证后续选择保持；Host 原子 update_store 与既有 replace 保留最新选择，R | Host 在真实启动中的交错保存 |
| 有服务切换为空选择 | C2 验证清理前拒绝及空 Basis 无 Node；R 核对旧 owner 清理先于发布 | 原生监督资源实际退出 |
| 空选择切换为服务 | C2 显式重新采纳及依赖闭包；R | 实际 B 的启动与 Agent 上下文 |
| 替换服务及其依赖 | C2、H1、R；旧 Binding 历史保留，当前目标按 Basis 筛选 | 实际进程清理与 B 的启动 |
| 旧运行清理失败 | C2 清理前拒绝；R 核对清理失败早于新 Basis 发布 | Host 清理故障注入、回执重试 |
| 新运行失败和恢复 | C2 JSON 回读；R 核对原子存储与既有补偿路径 | Host 提交故障、启动失败、进程中断恢复 |
| Preview 启停沿用本轮选择 | C2、R；独立 Preview 不传显式启动输入 | 实际 Preview 停止/启动 |
| 普通恢复保留本轮空快照 | C2 空 Basis 保持及回读 | App 重启、独立 Preview 命令 |
| 简洁展示下次配置 | U1 服务选择交互；配置说明和摘要入口零残留检查；C2 证明选择编辑不改本轮快照 | 原生 App |
| 读取失败和保存冲突 | U1 真实错误/重试/跨 Change 迟到隔离，R | 原生 Host 异步与存储冲突 |
| 当前观察与历史证据保持归属 | H1、R；worker/reviewer 读取本轮 Basis，历史读删与租约释放按原身份 | 真实 Agent、新旧 Capture/Evidence/Review 实机读回 |

初次实现时 1565 个 Current Scenario 的 Catalog 结构校验通过，`needsMaintenance: 36` 与当时施工前 init 相同。展示精简后校验覆盖 1568 个 Current Scenario，`needsMaintenance` 仍为 36；执行结果见 verification.md。此 Change 未推广 Current，未修改 Catalog 或替既有维护项制造通过结论。
