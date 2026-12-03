# 验证记录

日期：2026-10-13。施工基线：`387e0939c`；分支：`codex/fix-effect-receipt-recovery`。状态为 Proposed，本记录不推广 Current。

## 现象与因果证据

用户错误为 `40502 / changeAuthorityRejected`，经 `projectPreparation` 传播。诊断日志中的 errorId 与用户提供内容一致。

对实际 Project 数据库只读核对：layout/user_version 为 10；退役 Effect 描述 0 条，退役 `adoptBaseline` 步骤 0 条；17 条 Effect 中 12 条 Settled、5 条 Failed。触发启动比较的 5 条均属于同一 Change 的已成功结算 Accept 步骤：当前 state 为 Settled，原 Prepare 命令响应为 Prepared，result 不同，change_id 相同。

普通只读 SQLite 连接在此环境报告 `unable to open database file`。随后确认无 WAL，使用 immutable 只读方式读取，并在读取前后验证文件大小和修改时间未变、WAL 仍不存在；未以该方式忽略已有 WAL，也未写用户数据。

`prepare_effect_with_scope` 原子保存命令原响应，`settle_effect` 更新当前 Effect；原持久化行为一致。错误发生在 `recover_after_restart` 的跨表相等门禁，不是数据来源退役，也不需要离线转换。

## 实际执行结果

| 验证 | 实际结果 |
| --- | --- |
| 修复前 `cargo test --offline --locked -p sdable-core --lib authority::repository::tests::effect_recovery -- --nocapture` | exit 101；2 passed / 2 failed。正常结算重启、写入失败重试后重启均复现同一 40502；两个退役拒绝测试通过 |
| 修复后 `cargo test --offline --locked -p sdable-core --lib authority::repository::tests -- --nocapture` | exit 0；31 passed / 0 failed / 0 ignored；746 项未选中 |
| `cargo check --offline --locked -p sdable-core --lib` | exit 0；非测试配置编译检查通过，不等于完成发布构建 |
| 打包 OpenSpec CLI `validate fix-effect-receipt-recovery --strict` | exit 0；Change valid |
| delta 与 coverage 完整三元组比对 | 9/9；missing=[]，extra=[]，无重复 |
| 既有 coverage checker 读取本 worktree 的 Current/Catalog | authority-persistence 共 21 个 Current Scenario；未绑定项为 0，不冒称本次全部执行 |
| `node quality/checks/check-source-size.ts` | exit 0；1000 行门禁通过 |
| 本次三个 Rust 文件的 `rustfmt --edition 2024 --config skip_children=true --check` | exit 0 |
| `git diff --check` | exit 0 |

新增测试使用真实生产 Repository 和 SQLite：覆盖 Project/Change 两种范围、Settled/Failed 两种结果、两次关闭重开、旧 writer lease 失效、原命令响应重放与当前结果保留。真实临时触发器注入结算写入失败，验证回滚后重试。原退役 Effect 测试迁至同职责的测试模块，扩展到两个退役描述；另验证旧 Accept 步骤仍拒绝且不改写。

coverage 首次执行因新 worktree 尚未安装 `ajv` 而退出 1。最终复用主工作区已安装依赖的既有检查器，先确认四个检查器入口文件与本 worktree 字节一致，明确以本 worktree 为 Current/Catalog 输入；未修改检查器或弱化检查。

## 未扩大处理的既有事项

测试编译报告两个未触及文件的 warning：`storage_compatibility/project_layout_v8/accept_v7.rs:5` 的 unused import，以及 `storage_compatibility/project_layout_v8/tests.rs:249` 的 unused mut。非测试编译只报告前一项。它们不阻断本次验证，未修改。

## 证据边界

- 用户数据库只读核对；未执行生产数据转换、替换、清理或生命周期修改。
- 已证明 Core 生产接口与真实 SQLite 的恢复行为；未在运行中的原生 App 或真实 Agent 中重新打开该项目。
- 未执行完整 Core/Host Catalog、前端构建、安装或发布；当前改动不触及 Host 接口或前端。
- 未合入 `init`、未推送、未进行 Human Accept 或 Current 推广。
