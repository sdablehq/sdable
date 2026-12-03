# Tasks

- [x] Audit Current/active deltas, group root causes and define shared ownership.
- [x] Implement source identity and preserve it through transport and persisted diagnostics.
- [x] Adapt final exit observation without changing cleanup or retry behavior.
- [x] Render and copy nested cause/handling trees; coalesce only explicit repeated identities.
- [x] Execute producer/boundary/consumer checks, verify persistence contract and record native/Agent and final browser limits in `verification.md`.
- [x] Validate Spec and scenario coverage, review task-only staged changes and commit.

## 2026-09-30 原因链与验证收敛

- [x] 收敛 ErrorInput 与标准原因链，适配全部实际调用方并删除旧过滤入口；最终 Core 全量仍有下述迁移身份阻塞。
- [x] 将 IPC 检查改为 AST／类型语义并执行生产错误适配器测试。
- [x] 核对可选参数与诊断字段、更新诊断完整复制、Service writer 登记；补齐退出改名后的错误 Catalog 登记。
- [x] 按责任映射执行 Spec、生产者、边界、消费者与恢复验证，在 verification.md 如实记录失败及真实 Agent／原生限制。
- [x] 用户已授权先合并当前改动，再在新上下文精简测试与运行时检查，包括迁移指纹冻结；原失败与历史回执继续保留。
- [x] 审查本任务差量，按用户明确要求携带已知指纹失败完成 Git 收束；完整通过与 Current／Human Accept 保持独立。
