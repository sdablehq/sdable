# 第一批删除验证

2026-10-15，基线 `4af0dc711`。

## 实际执行

`node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality` 加下列15个文件：agent-brand-marks、authority-summary-pages、change-deletion、change-identity-colors、change-temporal-facts、chat-governance、definition-review、draft-branch-confirmation、entity-read-projection、error-projection、markdown-rendering、preview-window-identity、project-entry-errors、response-i18n、settings-startup（均位于 `quality/cases/contracts/`，后缀 `.vitest.test.ts`）。

结果：15 files，13 passed / 2 failed；74 tests，72 passed / 2 failed。

- draft-branch-confirmation 的保留 Hook 行为用例：`assert.ok(error)` falsy（当前49行）。本批未修改此断言或其 fixture。
- entity-read-projection 的保留 visible subscription 行为用例：`TypeError: result.actionExecutions is not iterable`，生产消费者 `ApplicationErrorResults.observeCommand` 131行，经 desktop.invoke / ProjectProjectionCollection 到达当前测试174行。本批未修改此用例或其 fixture。

以上不能记为通过；不在删除批次修数据或产品逻辑。

`cargo test -p sdable-tauri-preview-integration builder_inspection --lib`：实际执行2个 synthetic parser cases，2 passed / 0 failed，10 filtered out。编译输出保留未触及的 `accept_v7.rs` unused import warning。

## 未执行范围

保留的 tauri-preview-window-management 原生/资源进程套件未执行；它需要 resource-host descriptor/prebuiltHost 和 bundle-writer-lock 等运行材料。本批仅删除其纯源码匹配用例。保留的 change-history Playwright 浏览器行为测试未执行；其删除只涉及独立纯源码不存在性用例。未运行大型 Core/Host 全套及真实 Agent/native 验收，不能推断其通过。

OpenSpec、coverage/Catalog 收口由父级 owner 执行；本 Agent 未改 Catalog、Definition 或 scenarioBasis，未提交。
