> 后续差量由 [configure-services-for-next-run](../configure-services-for-next-run/coverage.md) 追踪。本文件 Executed evidence 是原实现的历史记录；Running 只读用例随新差量调整，不声称覆盖新行为。

# Scenario coverage

Current remains unchanged. The existing preview-browser Catalog definition discovers quality/cases/preview/*.spec.ts and binds Current change-workspace-presentation / 详情固定四个职责页签并保留历史决定 / 定义和运行逐项查看. Proposed scenarios below are mapped explicitly here until Current promotion.

| Proposed Scenario | Executable evidence |
| --- | --- |
| Draft 编辑后进入 Running | runtime-configuration.spec.ts: Draft saves then becomes read-only on Running projection |
| 无编辑能力时重新查看 | runtime-configuration.spec.ts: read-only stages and blocked Draft; explicit empty selection |
| 配置读取失败后恢复查看 | runtime-configuration.spec.ts: failed selection read followed by reopening |

Tests exercise the production Definition layout, existing selectors and capability helper with simulated Host IPC. ProjectEntry is source-traced; it is not executed by this focused component fixture. They do not claim a real lifecycle transition, native Host execution, real Agent run, Human Accept or Current promotion. No SDable Agent connector is exposed in this session.

## Executed evidence

The focused browser suite executed 9 tests and all passed. Strict delta validation, Catalog/Scenario coverage and source-size checks passed. The initial Catalog frontend-build run failed on unrelated type errors; after the baseline repair, its three steps and the repeated 9 browser cases passed. See [verification](verification.md) for commands, red/green evidence and the retained initial failures.
