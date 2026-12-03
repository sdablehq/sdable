# Project 范围的 Bundle 占用查询验证

日期：2026-10-06。范围：`guard-preview-bundle-uninstall` 的占用扫描修订；Current 未推广。

## 原因与修复边界

旧查询在已激活 / 已登记 Project 的资源根之外，显式把 App 全局 `preview-runtime` 加入扫描集合。当前运行创建与启动测试已通过 `project_preview_providers` 路由到所属 Project 的 `ProjectDataPaths.resources/runtime`，全局根继续用于共享 Bundle 材料和缓存。其遗留 `attempts` 中只有历史 stopped 回执而缺少当前资源 owner 的记录会被判为未结算，从而阻止升级和卸载。

本次删除 `collect_occupied` 的全局根参数和 `RegistryState.preview_runtime_root` 字段；初始化只向 Provider Registry 传入共享材料根。保留已激活 Project 的运行快照、未打开的已登记 Project 的资源目录，以及 Service / Tilt 的原占用查询。项目根内缺失归属、损坏记录、停止失败仍不被当作空闲。未迁移或删除真实历史目录，也未改变 Bundle 使用锁、升级 / 卸载动作和 Settings 文案。

## 实际执行

| 检查 | 结果与证明范围 |
| --- | --- |
| 修复前：`cargo test --manifest-path src-tauri/Cargo.toml --lib --no-default-features control_plane::preview::bundle_usage::tests::project_receipts_protect_bundle_after_restart -- --exact` | exit 101，1 failed；在项目仅占用 Web 时实际返回 `{tauri, web}`，期望 `{web}`。用旧全局 Tauri 记录复现同一触发条件，未改断言掩盖失败。 |
| 修复后：`cargo test --manifest-path src-tauri/Cargo.toml --lib --no-default-features bundle_usage` | exit 0，5 passed、0 failed、0 ignored；包括旧全局残留排除、未打开及未准入项目的资源占用、owner 停止释放、运行整组引用、启动测试 cleanup 和损坏记录拒绝，以及命令 `inUse` 投影。 |
| `cargo check --manifest-path src-tauri/Cargo.toml --lib --no-default-features` | exit 0；生产 Host 库编译通过，验证状态字段删除后的初始化与调用方接线。 |
| `rustfmt --check --edition 2024 --config skip_children=true`，仅四个本次修改的 Rust 文件 | 首次发现两处换行差异，仅格式化对应两个文件后通过；没有递归格式化模块或仓库级格式化。 |
| `OPENSPEC_TELEMETRY=0 node .runtime/openspec/package/bin/openspec.js validate guard-preview-bundle-uninstall --strict --no-interactive` | 通过；证明 delta 结构合法，不代表 Scenario 已全部实测。 |
| Catalog `validateDefinitions` 与 `buildCoverageMatrix` | diagnostics 为空；`managed-component-delivery`、`project-data-isolation`、`workspace-runtime` 的 105 个 Current Scenario 均有映射。Catalog 和 Current 源码未修改。 |
| Proposed coverage 映射检查 | 本 Change 三份 delta 的 68 个 Scenario 标题均出现在 coverage 中；新增 Scenario 映射到增强后的既有邻近测试，不把其他计划行转为已验证。 |
| 旧入口与差量检查 | `src-tauri/src` 中 `preview_runtime_root` 零引用；`collect_occupied` 无全局根参数 / 回退；`git diff --check` 通过。 |

测试编译仍报告既有 unused import / dead code 警告（Core 1 项、Host test 8 项）；生产 Host check 有 25 项警告。未在本次范围内修改这些位置，也未将通过描述为零告警。

## 证据上限

本轮为外部开发工具执行的源码修复与 Host 邻近测试，不是 SDable 自托管施工。没有运行完整 Core / Host Catalog 套件、原生 App 升级点击或真实 Agent 路径；相关历史验收缺口保持原状。当前已运行 App 未替换或重启，新的查询逻辑需在重新构建并启动后生效。真实数据目录保持不变，不把旧全局记录排除于当前运行查询等同于这些历史资源已经清理。提交只收束代码改动，不表示 Ready、Human Accept、合并或发布。
