# 第一批：删除源码形状测试清单

基线：`4af0dc711`，隔离工作树 `codex/adopt-vitest`。本清单仅记录测试删除，不改变产品行为、Current、Scenario identity 或历史 scenarioBasis。

判定：直接读取真实产品源码后匹配字面量、正则、结构、调用顺序、旧模块存在性，以及由真实源码正则提取 Schema 后执行 wire 的测试均删除。真实运行结果、历史格式、许可证与资产 provenance、synthetic parser/compiler 输入和通用工程政策保留。

| 文件 | 原用例 | 剩余用例 | 完整删除 |
| --- | ---: | ---: | ---: |
| `previews/tauri/integration/src/builder_inspection/tests.rs` | 3 | 2 | 1 |
| `quality/cases/contracts/about-settings.vitest.test.ts` | 5 | 0 | 5 |
| `quality/cases/contracts/agent-brand-marks.vitest.test.ts` | 11 | 7 | 4 |
| `quality/cases/contracts/authority-summary-pages.vitest.test.ts` | 2 | 1 | 1 |
| `quality/cases/contracts/change-deletion.vitest.test.ts` | 5 | 2 | 3 |
| `quality/cases/contracts/change-identity-colors.vitest.test.ts` | 5 | 4 | 1 |
| `quality/cases/contracts/change-temporal-facts.vitest.test.ts` | 7 | 4 | 3 |
| `quality/cases/contracts/chat-governance.vitest.test.ts` | 35 | 1 | 34 |
| `quality/cases/contracts/definition-review.vitest.test.ts` | 15 | 14 | 1 |
| `quality/cases/contracts/draft-branch-confirmation.vitest.test.ts` | 2 | 1 | 1 |
| `quality/cases/contracts/entity-read-projection.vitest.test.ts` | 11 | 9 | 2 |
| `quality/cases/contracts/error-projection.vitest.test.ts` | 15 | 13 | 2 |
| `quality/cases/contracts/markdown-rendering.vitest.test.ts` | 6 | 4 | 2 |
| `quality/cases/contracts/mcp-tool-schema.vitest.test.ts` | 1 | 0 | 1 |
| `quality/cases/contracts/preview-lifecycle.vitest.test.ts` | 6 | 0 | 6 |
| `quality/cases/contracts/preview-window-identity.vitest.test.ts` | 8 | 7 | 1 |
| `quality/cases/contracts/project-entry-errors.vitest.test.ts` | 3 | 2 | 1 |
| `quality/cases/contracts/response-i18n.vitest.test.ts` | 4 | 2 | 2 |
| `quality/cases/contracts/settings-startup.vitest.test.ts` | 4 | 3 | 1 |
| `quality/cases/contracts/tauri-preview-window-management.vitest.test.ts` | 11 | 10 | 1 |
| `quality/cases/preview/change-history.spec.ts` | 33 | 32 | 1 |

合计：21 个测试文件，删除 74 个完整用例；其中 3 个文件整删，18 个混合文件保留行为或资产/许可证断言。另删除无消费者的 `quality/config/source-contract.ts`。

混合断言删除：authority-summary-pages 的旧模块存在性与 desktop 源码断言；change-temporal-facts 的 ChangeTimes 源码断言；response-i18n 的两条 errorCatalog 源码否定断言；entity-read-projection 的 subscriptions 源码形状断言（保留 invalidate/read 实际结果）；agent-brand-marks 的注册表派生循环、源码/样式/viewBox/staging 断言，保留许可证 digest、官方黑白 SVG 几何、provenance 和品牌文档边界。

preview-lifecycle 唯一 wire case 也整删：其输入 Schema 依赖 `adapter.match(...)` 从真实 Rust 源码提取；未新增固定 Schema 或平行替代实现。

## 全仓残留检查边界

扫描 `crates`、`apps`、`packages`、`previews`、`connectors`、`quality`、`tooling`、`scripts` 中 Rust、TS/TSX、JS/MJS 与 Python 的 readFile/readFileSync/read_to_string/read_text/include_str 读取入口，并复核读取相关测试及生产资源读取。发现的 entity-read-projection 混合源码断言已归入本批删除；未发现需追加删除的同类产品源码匹配测试。

保留项：SQL/JSON 历史 fixtures 与真实 producer；编译/类型/依赖工程政策及 quality-boundary；enum-mapping 的真实 compiler 反例；fake webdriver 参数装配；产物隔离；真实进程/wire/runtime 结果；source mutation 后执行真实转换/打包程序的兼容及失败测试。Rust include!/UUID 与剩余测试数据路径整理由后续独立批次负责。
