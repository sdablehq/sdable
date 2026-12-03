2026-10-07 补充状态：初始 B1/B2 已在交付工作区改造中收束，真实旧包升级、拒绝和重开已实际通过，完整 Requirement 已推广 Current。当前证据见 [推广记录](../reorganize-delivery-workspaces/current-promotion.md) 与 [工作区验证](../reorganize-delivery-workspaces/verification.md)。以下 2026-10-06 记录保留首次失败及当时未执行的事实，不表示当前仍被 B1/B2 阻断。实际用户 App 的原生升级与真实 Agent Service 观察仍未取得。

# 实施与验证记录

## 2026-10-06 初始材料

- 源基线：ac078819c；施工位于独立 worktree，初始无已有工作区改动。
- 真实旧 Tauri 归档：sdable-preview-tauri-0.1.0-darwin-aarch64.tar.gz，SHA-256 448876ca3ef9d577f992c0782139d84f153f9e9ae3ed9f85ab95e7b415cac41e。
- 旧归档摘要、Catalog 与已安装 manifest/活动记录相同；旧归档与安装目录均无 service-bundle/protocol.json，安装读取实际 ENOENT。安装 entry 与归档逐字节一致，旧入口只接受 Service 协议 1。
- 当前源码要求 Service 协议 2 与资源协议 2；旧归档创建于 2026-09-27，协议 2 Host 变更 545f6f05d 于 2026-10-02 进入仓库。
- 本机配置与历史数据未修改；未尝试绕过旧包校验。

## 已执行检查

| 检查 | 实际结果 | 证明边界 |
| --- | --- | --- |
| openspec validate release-tauri-bundle-0-1-1 --strict --no-interactive | exit 0，Change valid | 本 Change 格式和结构 |
| openspec validate --all --strict --no-interactive | exit 0，90 passed / 0 failed；日志 .runtime/tauri-0.1.1-openspec.log | Current 与 active Changes 格式校验，不代表行为全部成立 |
| node quality/run-test-plan.ts coverage | exit 0；日志 .runtime/tauri-0.1.1-coverage.log | Current Scenario 覆盖登记；新增 delta 由本 Change 的 coverage.md 单独映射 |
| inspectReleaseFramework() 版本一致性 | exit 0；Tauri unit / packaged / manifest 均 0.1.1，Web 0.1.0 | 版本与发布单元登记一致 |
| node scripts/check-release-framework.ts impact ac078819c | exit 0；Affected units: none，Release intent units: none | 本次版本元数据按已有规则不产生额外 release intent；不能代替全仓检查 |
| pnpm release:check | exit 1，已有 6 个未分类路径，见 B2 | 原始失败保留，完整发布门禁未通过 |
| 生产打包入口内 pnpm typecheck | 4 projects / 713 maintained sources passed | 类型覆盖，不代表安装或原生运行 |
| node scripts/package-preview-bundle.ts tauri | 初次 exit 1，缺少工作树 Codex ACP 构建材料；经既有 build-app-runtime 准备后重跑 exit 0 | 原失败与重跑日志分别为 .runtime/tauri-0.1.1-packaging.log、.runtime/tauri-0.1.1-packaging-after-preparation.log；仅证明隔离目录生成签名候选 |
| 候选签名、摘要、大小、归档所含协议与直接入口材料 | exit 0；.runtime/tauri-0.1.1-artifact-verification.json | 用受信公钥验证 Ed25519 签名，解包实际归档后从仓库外工作目录执行 schema/templates/validate，协议 1 请求实际被拒绝；Host 所需文件的完整性校验仍未通过，不能代替 Host Registry 升级 |
| 真实旧包的 Registry 专项测试 | Cargo exit 101；实际执行 1 test，0 passed / 1 failed / 0 ignored / 898 filtered out | 编译完成，执行在候选 install 处失败；详情见下一节，后续断言未执行 |
| 子 Agent 只读复核 | 未发现 B1/B2 之外的新差量问题；已按复核收窄材料检查措辞 | 版本、材料、测试准备和证据边界审查；不代替测试执行、原生 App 或真实 Agent 观察 |

第三方 notices 在当前本地模式生成：980 packages、missingTexts 1、runtimeGaps []。未执行公开分发所需的严格发布路径，不据此宣称公开分发完备。

## 签名候选

- 文件：.runtime/preview-dist/sdable-preview-tauri-0.1.1-darwin-aarch64.tar.gz。
- 大小：43499506 bytes。
- SHA-256：1de91b0ed87d14a661cf875a960469be08535d21b9f1c5e8142fda4e46fd3838。
- 外层 Preview 协议保持 1；Service 声明为 protocolVersion 2、resourceProtocolVersion 2。
- cua-sdk.mjs 存在；已退役的 cua-transport.mjs 不存在。
- 工作树候选 Catalog 的 Web 条目与原 Catalog 深比较一致，Web 归档逐字节一致；App、Web 版本未改。
- 此候选只写入隔离工作树；实际 App 使用的本地 Catalog、已安装 0.1.0 和项目数据未更新。

## Registry 实际执行与限制

实际命令从仓库外工作目录运行，使用 CARGO_BUILD_JOBS=2、SDABLE_TEST_BUNDLE_CATALOG 指向本次签名 Catalog、SDABLE_TEST_OLD_TAURI_ARCHIVE 指向上述真实旧归档：

```text
cargo test --manifest-path <worktree>/src-tauri/Cargo.toml --lib --no-default-features preview_bundle::live_tests::signed_tauri_release_upgrades_real_old_material_and_preserves_it_on_protocol_failure -- --ignored --exact --nocapture --test-threads=1
```

编译完成，实际执行在 live_tests.rs 的 signed candidate install 断言失败，诊断为 tauri Preview Bundle archive is incomplete，符合 B1 的退役文件门禁。完整日志：.runtime/tauri-0.1.1-registry-test.log。未修改断言、补回旧 transport、跳过失败或无依据重跑。

测试准备使用固定摘要的真实旧归档字节，在隔离根重建历史 manifest 并调用既有 prepare_installations；这不是声称旧包可通过当前安装门禁。以下步骤虽然已经编译，均未执行到，不能记为通过：

- 缺失或协议 1 候选的生产 upgrade 拒绝、旧活动身份保留及重开读取。
- 真实旧 0.1.0 到签名 0.1.1 的 Registry upgrade、旧材料退役及重开。
- 升级后经过 Host service_bundle::call 的 schema/templates/validate。

直接归档入口执行成功与上述未执行的 Host 路径是不同证据层。原生 App 只观察到现有 0.1.0 与升级按钮不可用；未执行升级、配置写入、Preview 启动或真实 Agent 请求。

## 有限阻塞清单

| ID | 证据、边界与影响 | 当前处理 |
| --- | --- | --- |
| B1 | stage-preview-tauri.ts 已删除 cua-transport.mjs 并交付 cua-sdk.mjs；Host delivery/validation.rs 与 required_files_ready 仍要求 cua-transport.mjs。真实候选 install 已被当前 Host 完整性校验拒绝。 | 已请求用户决定是否将 Host 校验适配及重新构建 App 纳入范围；等待期间只做独立候选和验证准备。不得恢复旧 transport 冒充修复。 |
| B2 | release:check 的全仓归属检查报告 connectors/codex-acp/ContextObservation.ts、LICENSE、PROVENANCE.md、source.patch，scripts/build-codex-acp.ts 与 scripts/stage-web-preview-runtime.ts 未分类。 | 与本次初始版本登记无关；已请求是否纳入这 6 个路径的发布归属修正。未修规则或规避原失败。 |

由于实际 Registry 验证与完整发布门禁失败，当前不更新 App 的本地 Catalog、不安装候选、不创建交付 commit。改动和产物保留在附属工作树，等待明确范围后继续收束。

本次工作由外部工具与子 Agent 协调，不宣称 SDable 已自托管，也不代表 Human Accept、远程公开发布或 Current 推广。
