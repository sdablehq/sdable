# Verification

执行日期：2026-11-14。本次是外部工程工作，未代替 Human Definition 确认或 Accept；Current 未推广。

## 实际执行

- OpenSpec CLI：`validate derive-managed-status-from-current-facts --strict --json`、`validate check-draft-openspec-before-start --strict --json` 均通过。
- Scenario coverage：解析 delta 的 30 个 Scenario，与 coverage 表逐项同序比较，检查每个目标测试名称确实存在；通过。仓库 `node quality/run-test-plan.ts coverage` 完成，输出 Current 映射，不冒充新 delta 的运行证据。
- Core：`node tooling/build/src/application-build-context.ts --env test run cargo test --offline --locked -p sdable-core --lib orchestration::`，34 通过。
- Host：同 build context 下 `cargo test --offline --locked --config 'profile.test.package.sdable-desktop.debug=0' --config 'profile.test.package.sdable-desktop.incremental=false' -p sdable-desktop --lib commands::orchestration::`，最终 28 通过。
- 原验收 owner：相同 Host 命令筛选 `original_failure_identity_survives_owner_result_readback`，1 通过。
- 浏览器：`node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts` 选择 OrchestrationControls、OrchestrationAdoption、OrchestrationSidebarLayout 三文件，30 通过；新增连续通知竞争后单跑 Controls，17 通过（其余 14 项未修改，总计 31 个不同测试）。
- `node quality/typecheck.ts`：12 projects / 1483 maintained sources 通过（包含最终新增测试）。
- Catalog `node quality/run-test-plan.ts frontend-build --no-report` 首次在源材料冻结阶段终止，未执行构建：添加最终浏览器回归导致 source changed after freeze copy。记录为不完整，不算构建失败或通过；第二次也在冻结阶段因并发任务修改 `apps/desktop/host/src/commands/change/work_round/control.rs` 中止；两次均未执行构建。将本任务文件复制至独立 managed worktree 后经相同 Catalog 重新验证，`frontend-build` 1/1 通过（生产构建、测试产物隔离、bundle chunks 三步骤）。记录：`.test-results/runs/2026-11-14T04-52-07-189Z-1f8f6a6b/summary.json`；清理临时 worktree 前已将 summary/events/logs 复制回原工作区保留。构建前后逐文件确认本任务代码与原工作区一致。

## 独立 CR

独立 Agent 只读审查并复审最终代码，无剩余可操作 finding。发现并处理：Ready 排序饥饿、慢 preflight 与人工事项竞争、重复托管 retry 控制路径、active delta 旧等待语义、历史错误覆盖当前诊断、同 revision 人工事项解除后缓存阻止恢复。新增/调整邻近回归对应验证。

## 限制与保留事实

- 未执行原生 App、真实 Agent 端到端、完整 Core/Host 套件或原生生产打包；受控 owner/浏览器测试不替代这些证据。
- 未改变持久 schema 或 payload 结构，无数据版本变更。原失败回执、授权和未知操作身份保留。
- Rust 测试构建有既有 unused/dead-code/private-interface 与 linker unwind 警告，未为本任务修复无关警告。
- 浏览器共享按钮 helper 的既有定位失败已用修改前测试副本复现；用户明确授权后支持 aria-label，保留全部断言。
- 本任务不纳入并发 evidence presentation、其他 active delta 或 catalog lock 改动。

- `node quality/checks/check-source-size.ts` 与 `git diff --check` 通过；所有本任务行为文件均低于 900 物理行。旧托管 `retry` 命令、方法及 UI 调用零命中。既有 owner backpressure 的 25ms 延迟重试未修改，没有新增周期定时器。

## 2026-11-18 容量设置行

本次增补「按设置行编辑容量」场景。OpenSpec strict 校验通过。单 worker 执行 `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts apps/desktop/src/features/orchestration/OrchestrationControls.browser.vitest.test.tsx --maxWorkers=1`，Chromium 中 21 项全部通过，覆盖设置行布局、仅在改动时显示标题操作、改回、取消、确认回读，以及既有的非法容量和失败重试。采用模拟 IPC，本次未运行原生应用。

## 2026-11-18 精简托管队列

执行 `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts OrchestrationControls.browser.vitest.test.tsx OrchestrationAdoption.browser.vitest.test.tsx --maxWorkers=1`，两个文件 31 项全部通过。Chromium 使用模拟 IPC，覆盖候选按需查询、键盘托付及焦点、活动关系退出、阻塞与在途状态、按需详情和就地重试。本次未启动原生桌面应用。

Current coverage 矩阵生成成功，32 个托管 delta 场景与覆盖表逐项对应。三个相关 change 均通过 OpenSpec strict。首次校验发现 `scope-domain-projections` 的 MODIFIED Requirement 已缺少 14 项 Current 场景；已获准从 Current 原文补齐，逐项比对并重验通过。

## 五项裁决后的临时名额复核

D4 对齐 change-lifecycle 的「人工工作和来源 Session 接续」。新编 Core 的八个 `orchestration::human_start_tests` 全部通过，覆盖同一授权下名额结束后重新分组、仍有外部执行时释放旧阻塞计数、当前原因写入、数据库重开后再次观察，以及原操作与终态历史。暂停和重启仍围住新的自动调度。基线 Host 测试和原生探针旧记录只证明当时的行为。新的 Host 回归 `interrupted_admission_keeps_original_capacity_until_explicit_play_or_real_end` 与已改为在托管暂停下观察 Ready 的探针尚未运行。

本轮 managed CLI 对本旧 Change 的 strict 返回 1，两项既有 MODIFIED Requirement（工作组与阻塞组共同约束托管在途任务、居中弹窗管理容量和具名托管任务）正文超过 500 字符。后者的展示文案由界面 owner 承接。候选 `migrate-change-lifecycle` 独立通过 strict。原 2026-11-14 结果保留在上文。
