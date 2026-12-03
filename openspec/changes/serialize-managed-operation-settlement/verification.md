# 验证记录

日期：2026-11-08（Asia/Shanghai）。施工基线：`e72ca7fc1`。本差量保持 Proposed。

## 事故证据与责任边界

- 本机 Host 诊断中的 errorId 与报告 `D-V7MJA-1` 一致。21:25:30.073，原操作的 `approveAndRun` Action 已完成；21:25:31.986，下一次权威写入因 `Settled operation cannot be rewritten` 回滚并报告 40502。同一构建还记录了两次同序现象。
- 用包含 WAL 的 SQLite 只读连接按原命令 ID 核对：三条 Start 均为 `succeeded`，持久结果均为启动命令响应（`change`、`services`、`sessionId`），不是 Action 投影。主报告对应 Change 仍为 Running；托管配置记录 `paused=true`、`pauseReason=failure`。日志未保存拒绝写入的 payload；代码路径和受控回归用于证明两种结果如何形成冲突。
- worker 通过启动响应结算，驱动通过同一命令 ID 的已完成 Action 结算。Prepare Accept 和 Accept 也由后台 worker 与驱动共享同一结算交接。修复在 Host 既有 worker 登记处确定谁可结算；worker 释放后驱动先回读原 ID。Core 的终态保护和原领域回执均保留。
- 对照 [Kubernetes client-go workqueue](https://pkg.go.dev/k8s.io/client-go/util/workqueue) 的同一 key 串行处理与完成后重读模型：本地复用既有 worker、唤醒及持久回执。该库的内存队列本身不能替代本项目的回执与重启对账。

## 验证

- Proposed 与 `change-orchestration` Current 的 OpenSpec 严格校验通过；Current 只有既有长 Requirement 提示。Proposed Scenario 与三个 Rust 测试入口比对 3/3。
- Current 的 Catalog 矩阵能读取该能力的 64 个场景，当前目录均无绑定；本次以 Proposed 的精确映射和实际 Host 执行为证，不修改 Current 或补录无关历史覆盖。
- 仓库级源码行数检查在既有 `authority/repository/evidence_review/tests/continuation.rs` 报超限。Host owner 边界检查只报告既有 `evidence_review`、`implement_change_execution` 和 `work_round` 路径。本次改动文件均未命中上述检查。
- 首次直接调用 Cargo 缺少必需的应用构建配置，未执行测试；改用仓库的 `application-build-context.ts --env test` 入口。
- 支持入口首次编译时磁盘空间不足，未执行测试。仅清理本次失败编译留下的 83 个对象，随后减少 Host 测试调试信息和增量缓存；未改测试或构建门禁。
- 实际执行：`node tooling/build/src/application-build-context.ts --env test run cargo test --offline --locked --config 'profile.test.package.sdable-desktop.debug=0' --config 'profile.test.package.sdable-desktop.incremental=false' -p sdable-desktop --lib commands::orchestration::`，退出码 0，24 通过、0 失败、0 忽略，三个 Proposed 场景均实际执行。保留已有 Rust warnings 与本次链接器 unwind 表提示。
- 四个改动 Rust 文件的定向 `rustfmt --check` 及差量空白检查通过。

未修改生产数据库、恢复托管、发布或部署。事故数据来自已运行的原生 App；修复后的测试不等于在原生 App 中再次使用真实 Agent。
