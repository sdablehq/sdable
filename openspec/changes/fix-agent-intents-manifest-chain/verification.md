# 验证记录

日期：2026-10-15。修复范围为 Host 发布清单的来源表示；不改变任何数据转换或既有数据版本。

## 原始失败

运行 `node quality/checks/check-tauri-bundle.ts`，exit 1，复现 `Missing or ambiguous migration step for app.agent-intents from managed:3`。实际 Bundle 清单当前版本 4，支持来源包含 `managed:3`，而相邻步骤为数字 `3→4`；发布锁当前版本为 3。

## 已通过

| 验证 | 实际结果 |
| --- | --- |
| `node --test quality/cases/scripts/storage-compatibility.test.ts quality/cases/scripts/storage-distribution.test.ts` | 14 passed，0 failed；覆盖缺步、歧义、发布合约与历史步骤、真实出口调用和 Bundle 路径映射 |
| 本 Change 与 `storage-compatibility` Current 的 OpenSpec `validate --strict --json --no-interactive` | 两项分别 passed；Change 正确识别 `skip_specs: true`，无产品 delta |
| 既有 `buildCoverageMatrix(testDefinitions)` | 1812 个 Current Scenario；本次 4 个关联 Scenario 均存在且有 Catalog definition，不改 Catalog |
| `rustfmt --check --edition 2024 --config skip_children=true`，仅本次两份 Rust 文件 | passed；首次检查只发现修改后断言换行，已仅格式化该测试文件并复验 |
| `node tooling/build/src/application-build-context.ts --env test run node apps/desktop/scripts/package-tauri.ts app` | exit 0；release App 实际重新编译、Bundle 生成、源码和产物质量边界通过；原 `check-tauri-bundle.ts` 通过全部 19 个 App/Core 格式 |
| `node quality/tools/check-storage-compatibility.ts --executable target/release/bundle/macos/SDable.app/Contents/MacOS/sdable-desktop` | exit 0；包含 Runtime 的完整清单 22 个格式通过 |
| 修复前后实际二进制导出清单深比较 | 唯一差异为 `app.agent-intents.supportedSources[2]` 从 `managed:3` 变为数字 3；所有步骤、版本、历史字段及其他格式相同 |
| 文档内部链接、修改文件规模与 `git diff --check` | 通过；行为文件 389 行，邻近测试 314 行，均未触发拆分门禁 |

本地构建日志与清单保存在忽略目录 `.test-results/agent-intents-manifest/`：`package-app.log`、`manifest-before.json`、`manifest-after.json`。release 构建保留 36 项 Host warning，没有将 warning 改写为失败或消除无关 warning。

## Host 测试编译阻塞

实际执行：

```sh
node tooling/build/src/application-build-context.ts --env test run cargo test --locked --manifest-path apps/desktop/host/Cargo.toml --lib --no-default-features agent_intents::tests -- --test-threads=2
```

exit 101，Host lib test 因 29 项既有编译错误未生成可运行测试二进制，Agent Intents 邻近测试与 SQLite 升级测试均未执行。错误与先前验证记录一致：

- `agents/catalog/metadata_tests.rs`、`agents/tests.rs`、`agent_availability/tests.rs`、`agent_connection_projection/tests.rs` 的旧 fixture 缺少 `diagnostic`。
- `acceptance_preflight/tests/diagnostics.rs` 引用不存在的 `validate_accept_openspec`。
- `startup_execution/tests.rs`、`live_agent_tests.rs` 的异步 fixture 返回类型不符合现有 tuple Output。

已字节核对这 7 份报错测试文件及 `startup_execution.rs` 与本轮起点 HEAD 相同；本次两份源码修改与这些文件无交集。仅完成关联性判断，未扩张修复、跳过测试或改写断言以制造通过。该失败不阻挡真实生产 Bundle 构建及清单验证，但保留 Host 测试未执行的限制。

## 证据边界与工程收束

`release/storage-compatibility-lock.json`、实际迁移、正式数据、安装中的 App 与用户配置未修改。原生 App 业务路径、真实数据迁移、真实 Agent 与 Human Accept 未执行；本次成功证明编译发布清单及本地打包恢复。

本次相称验证以真实生产 Bundle 编译、清单出口与既有缺链/合约校验为依据，原失败已消除且完整清单仅有预期字段变化。工程提交保留上述 Host 测试编译失败与未执行边界，不将生产构建通过替代 Host 单测通过；无关测试修复未纳入范围。
