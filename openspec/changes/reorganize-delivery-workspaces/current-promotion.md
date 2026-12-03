# 2026-10-07 分项 Current 推广

用户明确授权合并 `init` 并推进 Current。本次以实现 commit `65e7e326476df6182c35d5aa63310d5a795cfbc7` 为材料基线，只推广已闭合的完整 Requirement；不修改运行实现、历史安装或用户项目数据。

## 推广边界

- `deliver-managed-components` 的 7 个完整 Requirement 与 `release-tauri-bundle-0-1-1` 的 1 个完整 Requirement，共 20 个 Scenario，进入 [managed-component-delivery Current](../../specs/managed-component-delivery/spec.md)。
- 保留此前全部 Current Scenario 和未触及 Requirement 的完整文本；从原 active delta 删除已推广 Requirement。`guard-preview-bundle-uninstall` 的重叠条款仅同步新的 Current 材料声明基线，保留其资源清理差量。
- Tauri 修复 Change 的产品差量已全部清理，但实际用户 App 交付与真实 Agent Service 观察仍未完成，因此继续保留任务；`skip_specs: true` 只表示没有剩余 Proposed 产品语义，不表示整个 Change 已完成或已发布。
- Catalog 复用 `core`、`service-runtime` 与 `preview-browser`；将已有 3 个 ignored 真实材料用例登记为 `preview-bundle-upgrade-live`，各自继续要求已有签名 Catalog 和真实历史归档，不添加测试或另建调度器。只维护本次 20 个 Scenario 的 basis，其余 basis 保持原样。

## Scenario 与实际证据

| 完整 Requirement | Scenario | Catalog 定义 | 证据责任 |
| --- | --- | --- | --- |
| 组件身份与来源由声明决定 | 新增一个可独立下载组件 | core | bundle_declarations_control_expansion_and_invalid_material_fails；两产品严格装配及归档验证 |
| 组件身份与来源由声明决定 | 组件声明协议版本 | core | protocol_version_is_explicit；old_service_protocol_is_rejected_before_material_can_run；Tilt 不要求 Preview 协议 |
| 来源种类显式声明且不静默回退 | 发布来源不可用 | core | release_source_does_not_fall_back_and_signature_binds_notices；signed_catalog_controls_candidate_refresh_upgrade_and_uninstall |
| 来源种类显式声明且不静默回退 | 显式启用测试来源 | core | 环境来源投影与签名验证测试；原生隔离 IPC 使用显式本地签名来源 |
| 完整性与签名在发布前验证 | 摘要与清单不符 | core | tauri_bundle_is_verified_and_published_atomically；managed_tilt 的失败保留测试 |
| 完整性与签名在发布前验证 | 签名不可用 | core | invalid_signature_is_rejected_before_installation；Tilt 签名校验与不回退测试 |
| Preview 材料声明拥有必需文件清单 | 打包输入改变后安装和重开使用同一声明 | core / preview-bundle-upgrade-live | declared_materials_validate_identity_version_paths_and_presence；真实 Web/Tauri 归档安装与重开 |
| Preview 材料声明拥有必需文件清单 | 声明缺失损坏或声明文件不完整 | core / preview-bundle-upgrade-live | 材料声明身份、版本、越界路径与缺文件拒绝；真实缺声明候选保留旧活动身份 |
| Preview 材料声明拥有必需文件清单 | 历史安装通过显式新版恢复 | core / preview-bundle-upgrade-live | historical_manifests_without_materials_remain_unavailable；真实 Tauri/Web 0.1.0 → 0.1.1 升级及重开 |
| Bundle 版本不可用是预期配置状态 | 大版本升级后只有旧 Bundle | core / service-runtime | 旧协议拒绝与无材料声明历史配置不可用测试 |
| Bundle 版本不可用是预期配置状态 | 冻结版本缺失或安装恢复 | core / service-runtime | 历史 manifest/payload 不改写；真实升级后的 Host schema/templates/validate |
| Preview Bundle 本地测试来源 | 本地测试默认来源 | core | environment_registry_projects_the_selected_catalog_without_installing |
| Preview Bundle 本地测试来源 | 页面标识实际来源 | core / preview-browser | Host 来源投影；test source projection controls the local marker independently of catalog URI |
| Preview Bundle 本地测试来源 | 发布配置覆盖测试默认值 | core | 环境来源选择与 read_list_uses_installed_records_and_explicit_checks_only |
| Preview Bundle 安装信息由本机权威只读投影 | Human 查看 Bundle 安装信息 | core | current_installed_location_uses_the_same_selection_as_version_comparison；older_installed_location_follows_the_selected_manifest_and_survives_check_cache |
| Preview Bundle 安装信息由本机权威只读投影 | Bundle 安装信息无法确认 | core | absent_bundle_location_is_unknown_and_source_is_the_configured_catalog；unreadable_manifest_never_invents_an_installed_location |
| Preview Bundle 安装信息由本机权威只读投影 | 本地开发来源显示测试标记 | core / preview-browser | Host sourceKind 投影；同一 Settings 本地标记、刷新及 release/未知状态测试 |
| Preview Bundle 独立版本与发布 | 单独发布一个 Preview | core / service-runtime / preview-bundle-upgrade-live | 独立严格装配与签名验证；独立 Registry 安装/升级；初始 Tauri 候选未改变 Web 产物 |
| Preview Bundle 独立版本与发布 | 旧 Tauri Service 协议通过完整修复版本升级 | preview-bundle-upgrade-live | signed_tauri_release_upgrades_real_old_material_and_preserves_it_on_protocol_failure |
| Preview Bundle 独立版本与发布 | 修复候选缺少匹配的 Service 协议材料 | preview-bundle-upgrade-live | 同一真实旧包专项的缺声明、缺协议和不兼容协议分支；旧材料、活动身份及重开保留 |

## 执行记录

本次源码未改变；相称复核与实现阶段原始结果分开记录。Catalog Binding 只表示执行映射，不表示整套定义本轮全部通过。

| 范围 | 命令或材料 | 已取得结果 |
| --- | --- | --- |
| 本次 Preview Host 邻近测试 | `cargo test --manifest-path apps/desktop/host/Cargo.toml --lib --no-default-features preview_bundle:: -- --test-threads=1` | exit 0；37 passed / 0 failed / 3 ignored。日志 `.runtime/current-promotion-preview-tests.log`。3 个 ignored live 用例不计作本命令通过。 |
| 实现阶段真实旧 Tauri 升级 | `preview_bundle::live_tests::signed_tauri_release_upgrades_real_old_material_and_preserves_it_on_protocol_failure`，显式 `--ignored --exact` | 1 passed；真实 0.1.0 → 0.1.1、重开、缺声明/协议/不兼容拒绝、Host 配置调用。日志 `.runtime/workspace-preview-upgrade-materials-live-final.log`。 |
| 实现阶段真实旧 Web 升级 | `preview_bundle::live_tests::signed_web_release_upgrades_real_old_material_without_rewriting_history`，显式 `--ignored --exact` | 1 passed；旧材料字节、冻结引用和显式升级保持。日志 `.runtime/workspace-preview-web-011-upgrade-live.log`。 |
| 实现阶段材料与 Tilt 普通测试 | 材料声明/协议/历史配置专项 5 项；`managed_tilt` 普通测试 6 项 | 全部通过，分别见 `.runtime/workspace-preview-materials-install-focused-final.log` 与 `.runtime/workspace-managed-tilt-focused.log`。 |
| 实现阶段实际交付 | Web/Tauri 严格打包、最终签名/摘要/大小验证；原生隔离 App IPC 的 Web 安装与 Service 资格调用 | 通过；对应日志及实际资产摘要见 [工作区验证](verification.md)。这是隔离实例证据，不是实际用户安装升级或原生 Preview 全矩阵。 |
| 本次 Catalog 契约 | `node --test quality/cases/contracts/test-catalog.test.ts` | exit 0；7 passed / 0 failed。日志 `.runtime/current-promotion-catalog-contract-final.log`；最终条目修正后再次执行仍为 7 passed。 |
| 本次来源投影 UI | `node quality/node_modules/@playwright/test/cli.js test --config .runtime/workspace-managed-ui-final.config.mjs --grep 'test source projection controls the local marker independently of catalog URI'` | exit 0；1 passed。日志 `.runtime/current-promotion-source-ui-final.log`。首次从根执行 `pnpm exec playwright` 因根工作区没有该 binary 失败，保留 `.runtime/current-promotion-source-ui.log`；随后使用质量工作区已有入口。 |
| 本次 OpenSpec 与 coverage | `node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate --all --strict --no-interactive`；`node quality/run-test-plan.ts coverage` | 均 exit 0；OpenSpec 91 passed / 0 failed。日志 `.runtime/current-promotion-openspec.log`、`.runtime/current-promotion-coverage.log`。 |
| 本次边界一致性 | 完整 Requirement/Scenario 保留、剩余 delta 字节、Catalog 现有 steps/testSets 与其他 basis、新链接核对 | 全部通过；`.runtime/current-promotion-consistency.log`。 |

本次新增 live Catalog 条目的首次执行未进入测试：`--test-threads=1` 不被 Runner 的 Rust 执行适配器接受；误登记的 `upgrade` 能力又要求此机械材料测试不会产生的原生资源回执。两项均归属本次条目配置，已删除线程参数并将实际能力登记为 `mechanical`；原生资源门禁和测试断言未修改。首次失败保留于 `.runtime/current-promotion-catalog-live.log` 和 Run `2026-10-07T02-16-18-187Z-446b4bad`。同一 Catalog 入口修正后 exit 0，1/1 定义通过，实际 3 个用例全部 passed、0 failed；Run `2026-10-07T02-18-29-525Z-f05987f6`，日志 `.runtime/current-promotion-catalog-live-final.log`。


修正后执行命令为 `node quality/run-test-plan.ts preview-bundle-upgrade-live --workers 1 --no-report`；显式准备 `SDABLE_TEST_BUNDLE_CATALOG`、`SDABLE_TEST_OLD_TAURI_ARCHIVE` 与 `SDABLE_TEST_OLD_WEB_ARCHIVE`。签名候选为本次最终 Web/Tauri 0.1.1 归档，历史归档为真实 0.1.0 字节。材料冻结基于上述实现 commit 及本次 Spec/Catalog 差量；它不读取或更新实际用户的活动安装。

| Catalog 实际用例 | 结果 | 执行时间 |
| --- | --- | --- |
| `preview_bundle::live_tests::signed_release_bundles_install_reopen_and_uninstall` | passed | 32.987 秒 |
| `preview_bundle::live_tests::signed_tauri_release_upgrades_real_old_material_and_preserves_it_on_protocol_failure` | passed | 136.658 秒 |
| `preview_bundle::live_tests::signed_web_release_upgrades_real_old_material_without_rewriting_history` | passed | 52.753 秒 |

每一步只选择目标用例，其他 908 项为选择范围外；不将它们记作通过，也不把本次执行解释为完整 Host 套件通过。

## 继续 Proposed 或未完成的范围

- `deliver-managed-components` 剩余 7 个交付 Requirement、workspace-runtime 启动要求与 Tilt 准入完整 Requirement、Change 展示仍为 Proposed。安装取消/超时/退出、原生空 Service 和各生命周期入口的联合验收未闭合；不拆分完整 Requirement 的部分 Scenario 来提前推广。
- `fix-tilt-owner-initialization` 与上述 workspace-runtime 共享完整 Requirement，因此也不单独推广成可能覆盖后续缺失准入语义的旧版本。
- Connector 的公开 npm 来源、真实客户端更新后的兼容矩阵以及完整忙碌维护/恢复观察仍未闭合，`bind-codex-connector-to-sdable-release` 继续 Proposed。
- 既有 Core 失败、Browser 不一致和生产 chunk 体积门禁失败按 [工作区验证](verification.md) 原样保留；本次不修复、不修改断言、不排除失败来宣称整套通过。此前完整 Core 步骤失败后，未执行的完整 Host 步骤继续记为未执行。
- Git commit、合并及 Current 推广均不代表 SDable 生命周期推进、Human Definition 确认、Human Accept、自托管完成或远程公开发布。
