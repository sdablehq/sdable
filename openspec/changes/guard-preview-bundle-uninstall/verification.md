# 验证记录

此文件保留 2026-09-30 卸载保护的历史结果。2026-10-02 新增方案的文档检查见 [plan-verification.md](plan-verification.md)，产品验收见 [coverage.md](coverage.md) 的待执行计划；本记录不证明新增行为。

执行日期：2026-09-30。隔离工作树基于 `5d86ec1dd8be78b4502ba64f59071ef8a15cdea3`；分支 `codex/preview-uninstall`。仅复用现有 Node 依赖、打包依赖和 debug 编译缓存；测试资源在临时目录，未安装新 App、未卸载真实 Bundle、未修改真实 Project 数据。

## 实际执行

| 命令 / 过滤器 | 结果与范围 |
| --- | --- |
| OpenSpec `validate guard-preview-bundle-uninstall --strict` | 通过，4 个 Proposed Scenario |
| Current Catalog `validateCatalog` | 1493 Scenarios / 50 Definitions / 2 Sets；结构校验通过。3 个原有 needsMaintenance 与主工作区一致，均为 workspace-runtime 的执行环境场景，本次未改其范围 |
| `cargo test --manifest-path src-tauri/Cargo.toml --lib --no-default-features bundle_usage` | 5 passed：运行整体占用、启动测试清理、项目资源路径、无效结算拒绝、命令投影序列化 |
| 同一 Cargo 命令，过滤 `preview_bundle::` | 25 passed，1 ignored（既有 live 测试）；含锁内回查拒绝保留材料、安装/升级/卸载回归 |
| 同一 Cargo 命令，过滤 `service_bundle::` | 6 passed；冻结配置、停止/恢复与跨进程使用锁 |
| 同一 Cargo 命令，过滤 `workspace_tilt::ownership::tests` | 9 passed；当前运行整体清理前保留引用，Stopped 后释放；既有恢复路径 |
| 同一 Cargo 命令，过滤 `control_plane::exit::preview_tests` | 4 passed；复用的待清理判断及失败保持 |
| Playwright `settings-closeout.spec.ts settings-dependencies.spec.ts` | 21 passed；中英文、菜单/详情/确认、失效刷新、失败和恢复、旧响应不覆盖新事实 |
| Playwright `input-focus.spec.ts workspace-settings.spec.ts` | 26 passed；关联页面与订阅接线回归 |
| Playwright 复验 `occupied Bundle actions follow Host invalidation` | 2 passed；最终文案、无关 Bundle 的卸载项仍可用，并检查中文截图 |
| Playwright 复验 `failed occupancy refresh` | 2 passed；确认框内显示读取诊断、禁止未知占用卸载，恢复后可操作 |
| `node --test quality/cases/contracts/service-runtime.test.ts` | 8 passed，既有 Preview/Settings 契约回归 |
| TypeScript app `--noEmit` | 通过，缓存仅写入本次测试目录 |
| `node quality/checks/check-source-size.mjs` 与 `git diff --check` | 通过；Rust 格式化只作用于本次修改文件，禁止递归格式化其他子模块 |

首次 Cargo 编译只完成编译发现，因导入、类型推断和调用参数接线失败；修复后实际执行上述 49 个 Rust 用例均通过。编译仍显示 3 项无关存量 dead_code 警告，未改动其实现。Rust 回归原始日志保存在忽略的 `.test-results/preview-uninstall-final/`，中文界面截图为 `.test-results/preview-bundle-in-use.png`。

## 语义与权威

Preview 提供统一只读占用查询。它消费自己拥有的运行快照以及 Service、监督模块的公开查询，不解析下层内部文件或阶段。一个运行未整体清理完成时保守保留全部冻结 Bundle 引用，不为单个子资源提前释放。卸载在原有独占锁内重新查询；UI 禁用不替代 Host 校验。

Current 未推广；此交付仍为 Proposed。没有创建或推进 SDable 产品内 Change 生命周期，也没有以 Git commit 代替 Human Definition 确认或 Accept。错误 occurrence ID/操作关联仅完成只读方案审查，未修改错误 Schema 或持久化数据。

## 未执行范围

未进行已安装原生 App、真实 Agent 和真实 Bundle 卸载验收。浏览器 fixture 和 Rust 临时资源测试不能替代这些证据；完整仓库测试与发布检查未执行。此变更是 Human Settings 管理入口，无新增 Agent 模型或协议。
