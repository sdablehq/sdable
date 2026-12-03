> 2026-10-17 后续局部 Current 推广：仅本次验收顺序与子步骤摘要的两个完整 Requirement／10 个 Scenario 已移交 Current；执行内容五个 Scenario 暂缓推广；其余差量继续 active，历史日期记录与验证缺口不改写。准确范围与 Catalog／集成证据见 [promotion-stability.md](promotion-stability.md)。

# 2026-10-17 验收顺序与子步骤阅读稳定性

状态：实现、定向验证、独立 CR 与主 Agent 有边界验收已完成；本次由主 Agent 审查 staged diff 并提交工程收束，Current 未推广。

## 有限问题与统一边界

1. 实际普通／prepared 验收已先关闭 Change 使用者再删除工作区，但新计划枚举与注册顺序相反，Action 清理依赖又随 closing/state 增删。验收领域 AcceptStep::ALL 唯一规定新计划顺序，KEYS 从 ALL/key 派生；稳定 key 使用显式 match。AcceptProgress 对精确登记的新计划返回清理依赖，投影消费该定义。旧持久计划保留原序及已完成效果，不迁移、不恢复目录、不重放效果。普通／恢复 begin_change 和效果接纳复用 ALL；实际 owner 关闭与清理执行、统一 workspace_cleanup_admissible 后置条件保持。
2. 共享 ExecutionSteps 原活动段落随集合卸载／挂载并堆叠长名称。现有父步骤常驻一行摘要，最深活动路径避免重复计数，失败／待处理优先，主动展开；有效 key/controls 绑定 execution+step，只有损坏输入显示降级使用位置消歧。StatusList 提供显式开启的标题单行省略；完整文字仍可经步骤按钮的可访问名称与选中输出读取。
3. 动态浏览器验证发现选中步骤名称更新触发输出区滚动锚定，scrollTop 从120变141；共享输出区禁用该浏览器锚定后同身份更新保留120。未观察到 owner 状态回退，不将布局闪动等同于状态回退。
4. 主验收补测发现300/320px父元信息追加Awaiting action，摘要及后继位置往返移动20.296875px。统一修复为父元信息固定一行，等待只在摘要表达；无状态stepMetadata供行与选中详情复用，完整信息不依赖hover。平铺／叶原语义保留。正式回归覆盖needsInput、恢复active及父完成。

## 最后代码快照验证

日志保存在验证机 /tmp/accept-progress-*.log；浏览器 JSON 与截图在本 worktree 的 .test-results/playwright/。这些是本次隔离工程证据，不是产品持久验收记录。

| 检查 | 命令 | 实际结果 |
| --- | --- | --- |
| OpenSpec | `OPENSPEC_TELEMETRY=0 openspec validate govern-execution-progress --type change --strict --json --no-interactive`；同命令验证 `unify-domain-content-rendering` | 两份通过，issues=[] |
| Current Scenario coverage | `node quality/run-test-plan.ts coverage` | 退出0，生成 Current 矩阵；不将 Proposed 注册为 Current，已有未绑定项保持 |
| Core 验收 | `cargo test -p sdable-core acceptance --lib -- --nocapture` | 18/19；原 click_basis fixture 反序列化缺 `summary` 失败，未修未隐藏 |
| Core Action 投影 | `cargo test -p sdable-core action::accept_projection --lib -- --nocapture` | 5/5，通过新计划各阶段依赖、历史顺序与精确关联 |
| 前端单元 | `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts apps/desktop/src/features/actions/executionHierarchy.vitest.test.ts` | 6/6 |
| Rust 格式 | `rustfmt --edition 2024 --check`，仅本次五个 Rust 文件 | 通过；未运行仓库级格式化 |
| 前端类型 | `node node_modules/typescript/bin/tsc --noEmit -p apps/desktop/tsconfig.app.json --pretty false` | 退出0 |
| 浏览器 | `node quality/material-inputs/playwright-entry.ts execution-content.spec.ts accept-progress-dialog.spec.ts --config quality/playwright.config.ts` | 17/17，生产 StatusList/ExecutionContent 样式参与 |
| Host prepared | `TAURI_CONFIG='{"bundle":{"resources":[]}}' node tooling/build/src/application-build-context.ts run cargo test -p sdable-desktop commands::acceptance_prepared_execution --lib -- --nocapture` | 测试编译阻塞，未执行。原测试多处缺 diagnostic、validate_accept_openspec 未找到、startup_execution fixture async 输出不匹配；均未触及，未扩修 |
| Host production library | `TAURI_CONFIG='{"bundle":{"resources":[]}}' node tooling/build/src/application-build-context.ts run cargo check -p sdable-desktop --lib` | 退出0，41条既有warning保留；不等于Host测试执行 |

Host 环境准备复用 application-build-context 和 buildNpmRegistryBundle，初次缺配置及 sidecar 的错误属于环境缺件，补齐后仍保留上述基线测试编译错误。production library check 通过，但不替代测试执行。

Core 失败位置在 acceptance/tests.rs 的既有 click_basis 输入，在本次计划／投影逻辑之前反序列化失败；本 diff 未修改该输入或对应类型。完整组没有通过。

## 浏览器观察与基线接线

execution-content 原两项测试先复现失效 `.execution-content__steps`／`data-status=completed`／`data-blocked` 选择器失败；只改为 StatusList 的 success、dependency-blocked、mark，保留绿钩可访问状态、失败与输出断言。夹具原将 SCSS loader 置空，现显式编译生产 StatusList 样式。加载生产 Modal 后，遮罩会正确阻止点击背后卡片；双消费者测试按先弹窗、关闭后卡片的真实交互顺序验证，没有 force click。

- Preview 在300/320px的快切／空隙／并行／失败等待／恢复／父终态折叠摘要均21px；摘要 y=49.890625、后继主步骤 y=121.1875 保持。
- 展开后同身份长路径更新保持选中按钮焦点、选中输出与 scrollTop=120。220px 容器中的每个父步骤失败／Needs input 摘要 scrollWidth<=clientWidth；不只断言 DOM 含文字。
- Accept 新计划关闭完成后清理活动的顺序与依赖可读；Accept observation hook 的旧 revision／其他事件不覆盖当前输出，重连更新仍可读；Preview 展示 execution 切换不继承选择和展开，其夹具直接 updateNested，不覆盖 mergeExactExecution／mergeExecutionSnapshot 真实合并 owner。
- 截图：`execution-content-Preview--05794-g-state-across-live-changes/preview-{long-path,parallel,failure-waiting,narrow}.png`；`accept-progress-dialog-sha-c859a--Accept-and-ordinary-Action/accept-failure-waiting.png`；`accept-progress-dialog-new-1c1eb-re-before-workspace-cleanup/accept-closure-before-cleanup.png`。目录相对 `.test-results/playwright/artifacts/`。
- 布局测量附件 `summary-layout` 与 `collapsed-layout-300`／`collapsed-layout-320` 保存在 `.test-results/playwright/results.json`。

## 未验证边界

Host prepared、普通与恢复测试未实际执行；真实 Git/资源关闭和清理闭环不能由浏览器投影代替。未运行完整 Catalog Core/Host/前端构建、原生 App、真实 Agent，不执行真实用户工作区清理或产品 Human Accept。最终 Done 仍由 Core 提交，工程 commit 不表示 Human Accept、Current、合并或发布。

## 最终独立 CR 与主验收

独立上下文 CR 最终未发现阻塞交付的确定性缺陷，并独立执行两个新增 Core 用例通过。主 Agent 亲查最终 diff、截图、最新几何及相关日志，确认本次验收计划顺序与稳定子步骤摘要的有边界验收通过。Host 测试编译阻塞、Core 18/19 的既有失败、Preview 真实合并 owner、原生与真实 Agent 等上述缺口继续保留；本结论不提升这些证明范围。工程提交由主 Agent 收束，不表示 Human Accept、Current 推广、合并或发布。
