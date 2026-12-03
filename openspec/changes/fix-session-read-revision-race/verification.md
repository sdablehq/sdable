# 验证记录

验证日期：2026-10-02。

## 要证明的行为与观察

打开会话时，即使后台已更新同一 Session，已返回读取位置仍可安全确认。旧实现的回归实际返回 `StaleRevision { expected: 2, actual: 4 }`；修复后同一回归通过，并验证 Provider 身份、连接状态和模型选择全部保留，后来新增的一个锚点仍为未读。

乱序请求验证读取位置不倒退、空确认和重复位置不增加 revision。失败测试验证非法 Session、未来序号及重复 command ID 的载荷冲突保留各自错误身份，并且不更改原事实。当前 Project SQLite 的回执写入故障注入证明原事务回滚；重新提交和再次打开后可读取原回执，重放早期回执不会倒退后来成立的读取位置。

测试初次装配出现的所有权类型不匹配已修正。最初使用持久 trigger 的故障夹具被 Project schema 准入拒绝，因此不作为写入失败证据；最终复用仓库已有的连接局部 `TEMP TRIGGER` 方式，在当前数据库的实际增量事务中注入失败。没有放宽正式 schema 检查。

## 执行结果

| 检查 | 实际结果 |
| --- | --- |
| 旧实现运行新回归 | 版本 2→4、乱序请求、旧快照的范围错误三项复现版本门禁问题；当时的故障夹具装配问题单独处理，如上所述 |
| `cargo test --locked -p sdable-core --lib session::transcript::tests -- --nocapture` | 4 passed，0 failed |
| `cargo test --locked -p sdable-core --lib session::` | 115 passed，0 failed；包含既有已读范围、回执、会话隔离、生命周期及存储测试 |
| `node --test quality/cases/catalog/scenarios.test.ts quality/cases/contracts/session-rail-presentation.test.ts` | 16 passed，0 failed |
| `cargo check --locked --manifest-path src-tauri/Cargo.toml --no-default-features` | Core 与 Host 非测试编译通过；有 13 条未修改代码的 unused/dead-code warnings |
| 仓库锁定 OpenSpec CLI：`validate fix-session-read-revision-race --type change --strict --no-interactive` | 通过 |
| 同一 CLI 分别校验 `agent-conversation` 与 `workspace-navigation-presentation` Current Spec | 均通过 |
| 既有 `validateCatalog` 与 `buildCoverageMatrix`，以及本 delta 的场景/测试名称核对 | Catalog 结构有效；相关 Current 共 170 个 Scenario，0 个无绑定；Proposed 5 个 Scenario 对应 4 个真实执行的邻近测试 |
| `rustfmt --edition 2024 --check crates/sdable-core/src/session/transcript.rs`、`node quality/checks/check-source-size.ts`、`git diff --check` | 均通过；行为 owner 205 行，邻近测试 227 行 |

## 既存提示与证明边界

Catalog 当前共 1548 个 Scenario、39 个检查定义，仍报告 36 项待维护；本次没有改写 Current、coverage 基线或无关检查。最初包含 Core 二进制的测试编译还报告 `bundle-writer-lock.rs` 的既存 unused `Read` import，未修改。

本次执行的是受影响 Session 测试、相邻契约及生产编译，没有运行完整 Core/Host Catalog 套件。没有替换正在运行的 App，没有完成原生点击复测或真实 Provider 运行验收；测试中的 Provider 更新由真实 Core API 驱动，不能等同于 Provider 集成验证。没有提交 SDable Evidence、形成 Ready 或取得 Human Accept。Current 推广与发布不由本次工程提交推断。
