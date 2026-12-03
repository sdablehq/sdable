# Scenario coverage

| Delta Scenario | Implementation and verification |
| --- | --- |
| 首版不提供新的 Preview 操作 | Application configuration and Host refusal are checked by `omitted_production_preview_is_disabled_and_refused`. Tool omission and the surviving Evidence/Ready tools are checked by `deferred_preview_omits_tools_while_preserving_delivery`. The lifecycle-opening browser case verifies the actual App settings consumer with controlled Host IPC. Existing Capture and Evidence readers remain available. |
| 既有 Preview 配置不阻塞执行 | Startup admission uses a run-local empty service selection, keeps original configuration, and shares the established empty-graph path. Readiness skips Preview checks and the Agent receives unavailable Preview context. The actual production App startup, resume, Evidence and Accept path remains to be verified. |
| 测试构建保留 Preview | The application-configuration tests require Preview delivery in the test profile. The Host tool-selection test checks the enabled path. Current Preview Scenario associations remain in the Catalog. |
| 首版验收验证无 Preview 闭环 | The production workflow checks the effective config and the release PR route defers both Preview products. The macOS acceptance instructions require a signed App and a real Agent on the no-Preview path. Public artifact verification remains pending. |

The Current Scenario matrix continues to contain `没有可用 Preview`, `无服务目标时拒绝独立启动预览`, and `单独发布一个 Preview`. The first-release delta narrows the production delivery profile while preserving the Current Preview contract for enabled builds. The Catalog's Current coverage command does not promote or attest to Proposed Scenario execution.
