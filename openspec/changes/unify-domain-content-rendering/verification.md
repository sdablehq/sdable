# Implementation verification

状态：2026-09-26，首轮代码及仓库内验证完成；真实 Provider 正文路径、安装版 Tauri 观察和 Current 推广尚未完成。实施基线为 eab572ac，独立分支为 `codex/domain-content`。本记录不表示产品内 Definition 确认、Ready、Human Accept、合并或发布。

## Results

| 检查 | 实际结果 | 证明范围 |
| --- | --- | --- |
| 受影响 contracts | 93/93 通过 | 内容/确认规则、执行图、读取代际、删除与恢复、测试目录和工程策略 |
| Core history 过滤回归 | 34 通过、1 项既有生产规模测量 ignored | 真实 Rust 历史存储、原件校验、删除、回滚及重启合约；未修改 Rust |
| 执行 browser | 23 个唯一场景通过 | Preview/聊天/记录共用正文，精确回执、日志、旧事件和旧读取 |
| Definition browser | 7/7 通过；另 confirmation 7/7 通过 | 跨入口原文、流式乱序/中断、修订与精确确认拒绝恢复 |
| Evidence / history browser | 26/26 通过；最后图片焦点修复定向 1/1 通过 | 当前/历史来源、原件错误、四种类型、放大、依据变化和旧请求拒绝 |
| 页面集成 browser | 74 个唯一场景最终均通过 | 主批次 73 通过；修复夹具事件清理后定向复跑 16/16（含唯一失败及最终 Definition 接线） |
| 外观 browser | 9/9 通过，8 张矩阵截图 | 生产 CSS 依赖、品牌资源、2 语言 × 2 主题 × 字号边界、360px、键盘、滚动与阅读状态 |
| 前端类型与构建 | App TypeScript 无输出成功；Vite client production build 成功 | 不含原生打包、安装和运行；没有将根 tsc -b 或完整 pnpm build 宣称为通过 |
| source-size / style / copy | 均通过 | 现有文件门禁、主题/字号/动效角色及文案检查 |
| OpenSpec strict | 本 Change、redesign-execution-workspace、unify-change-workspace 均 valid | 三个 Proposed Change 格式有效；Current 未推广 |
| Current coverage | 14 capabilities、229 Scenarios、46 Test Definitions、0 未绑定 | 既有 Current 内容摘要和绑定完整；不覆盖本 Proposed |
| 替换检查 | 被替换的旧正文、旧图入口、等价步骤/Evidence 类型 CSS 零残留 | 按首轮消费者范围；Capture 和其他流程不属于本次替换 |

浏览器共 146 个去重场景；定向复跑不重复计数。初轮失败包括已替换 CSS 选择器、图节点状态断言，以及旧导航夹具的时间过滤/事件清理接口，修复后均保留原语义断言。另在审查中修复了真正的竞态：飞行中失效快照发布、失效缓存回放、删除后旧事件重新准入，以及历史依据更新后旧详情响应回写；它们均有成功、失败或恢复测试。

## Reproduction

以下命令在独立 worktree 根执行。工具版本来自该 checkout 的 lockfile 与现有安装依赖。

```sh
node --test tests/contracts/execution-read-merge.test.ts tests/contracts/execution-startup-graph.test.ts tests/contracts/preview-lifecycle.test.ts tests/contracts/definition-review.test.ts tests/contracts/chat-capability-views.test.ts tests/contracts/entity-read-projection.test.ts tests/contracts/authority-summary-pages.test.ts tests/contracts/change-detail-presentation.test.ts tests/contracts/spec-list-presentation.test.ts tests/contracts/test-catalog.test.ts tests/contracts/source-size-policy.test.ts tests/contracts/product-copy-policy.test.ts
cargo test --manifest-path crates/sdable-core/Cargo.toml history --offline
node node_modules/typescript/bin/tsc -p tsconfig.app.json --noEmit --incremental false --pretty false
node node_modules/vite/bin/vite.js build
node scripts/check-source-size.mjs
node scripts/check-style-contract.mjs
node scripts/check-product-copy.mjs
```

浏览器统一使用 `node node_modules/@playwright/test/cli.js test <files> --reporter=line --output <directory>`，实际分组如下：

| 分组 | tests/preview 下的文件 | 最终结果 |
| --- | --- | --- |
| 执行 | preview-lifecycle、session-execution-feedback、execution-content | 23 |
| Definition | definition-content、definition-reference-links、definition-revision | 7 |
| 确认控制器 | definition-confirmation | 7 |
| Evidence / 历史 | evidence-original、change-history | 26 |
| 页面集成 | execution-workspace、chat-capability-views、readable-evidence-review、workspace-projection-lifecycle、change-description-openspec、change-workspace | 74（包含定向复跑的最终结果） |
| 外观 | domain-content-appearance | 9 |

表中文件均带 `.spec.ts` 后缀。页面集成输出保存于 `.test-results/domain-final-integration/`，最后 16 项结果于 `.test-results/domain-final-targeted/`；确认控制器于 `.test-results/domain-definition-confirmation/`；外观 8 张图片于 `.test-results/domain-appearance/`。这些均为本地测试产物，不是受治理 Evidence 或发布附件。

OpenSpec 使用已有锁定运行包的 `openspec.js validate <change> --strict`，并设置 `OPENSPEC_TELEMETRY=0`。Current coverage 通过 `quality/catalog-preflight.mjs` 的 validateCatalog 与 `quality/coverage-report.mjs` 的 buildCoverageMatrix 计算；没有改动 COVERAGE_SPEC_BASIS。

## Consumer and authority audit

- 执行：ExecutionProgress 组合纯 ExecutionContent 和独立 ExecutionRuntimeLogs；聊天卡及 StartupReview 引用同一正文。旧线性步骤、旧 StartupReview 绘图和旧聊天步骤样式已移除。记录显示四类启停操作；日志明确属于 Attempt / Service。
- Definition：Review、ChangeOpenSpec、修订比较、ChangeDefinitionSection 和历史文档使用共同正文。ProjectEntry 收敛为入口编排；控制器与精确确认身份保留。
- Evidence：RequirementEvidenceTabs 与完整弹窗复用 useEvidenceOriginal 和 EvidenceContent；历史使用事件原件，不重新读取当前 ID。图片放大、Tab/Shift+Tab、Escape 和焦点返回在共享组件中实现。
- 历史：HistoryEventContent 对首轮事件作有限适配，ActionSettled 仅呈现真实摘要；数字或 null ErrorCode 按 Rust DTO 处理。其他已支持事件继续保留正文信息。
- 读取：ProjectProjectionCollection 通过 Host 快照投影集合成员；事件只更新已准入 ID，命令刷新不再绕过集合。Preview 当前身份由 Host status 给出；历史适用性来自 Core。没有新增持久 Schema、全局渲染 registry、删除 tombstone 或备用旧运行路径。

## Remaining acceptance boundary

- 未运行真实 Provider 生成本轮适用 Definition、Action 或 Evidence 并跨入口回读。已有 `scripts/verify-change-history-native.mjs` 只验证真实 Codex 创建 Draft 和 changeCreated 历史重启回读，不能替代本轮正文验收；本 worktree 未阶段化 Preview Tauri runtime。
- 未构建或安装本分支的 Tauri app，也未执行安装版原生窗口观察。浏览器样式、IPC 夹具和 Core 测试的通过不能扩展为原生证据。
- 开发流程仍是外部工具实施。未创建产品内治理记录、未代理 Human 确认或 Accept，Current 保持原样；相关任务继续待验证。

## Proposal baseline

前一文档提交 eab572ac 仅建立七份方案文件，并完成 7 条 Requirement、23 个 Scenario、31 个相对链接及原 Current coverage 的方案检查。上述实现结果是本轮追加的工程证据，不能追溯改写该方案提交为已实现或已验收。


## Engineering closeout

主代理已审查三个子代理的职责边界和整合 diff；执行组对最终五个集成文件作只读复核，未发现新的 P1/P2 问题。最后移除了命令路径重复投影刷新，受影响 controller 浏览器定向 10/10、contract 定向 47/47 与 App TypeScript 再次通过，复跑不增加前述唯一场景总数。

本次 commit 仅包含本 Change 的实现、测试、测试目录和三个 Proposed Change 的衔接文档；依赖与测试产物被排除。原 checkout 的既有未跟踪可视化文件不在本 worktree，也未纳入提交。最后补充完成卡片回归：普通完成保持折叠，持久记录仍含 blocker、Human blockers 或失败步骤时正文直接可见；execution-content 定向 2/2 与 TypeScript 通过。工程收束不代表 Human Accept；原生、真实 Provider 与 Current 推广任务仍未完成。

## init 合并态验证（2026-09-26）

Human 明确要求合并到 init。整合分支 codex/domain-content-init 以 init 8fd1147c6 为第一父基线，合入实现提交 2c77303db；在原独立 worktree 完成整合，主 checkout 的既有未跟踪可视化文件保持独立。

- 代码自动合并；唯一文本冲突来自已归档的 redesign-execution-workspace coverage。保留 init 归档快照，在本 Change 新增 preview-runtime MODIFIED delta，完整保留 Current 的“并行步骤汇合”Scenario；仍 active 的 unify-change-workspace 继续对齐执行记录入口。本轮没有修改 Current、archive、依赖或 service-configuration 实现。
- 合并态 contracts 96/96 通过：首轮 12 个文件，加 service-configuration-descriptor.test.ts。首次有一条静态断言仍绑定旧 input:focus 写法；按 init 已有 outline:none / box-shadow:none 规则更新，产品样式保持原样。
- 合并态 browser 共 168 个唯一场景：首轮 16 个测试文件，加 workspace-settings 和 input-focus。主批次 167 通过，Board 筛选按钮在 1600→700 缩放后的坐标比较失败；三次独立几何采样未复现稳定布局偏差。将分次坐标读取改为同帧读取和条件等待，保留原不占行及位于画布右侧约束，定向重复 5/5 通过。原始瞬时偏移的根因未确认，未据此修改产品布局；trace 留在本地测试产物。最终 168 个唯一场景均有通过结果，复跑不累加计数。
- App TypeScript、Vite production build、source-size、style、copy 通过。OpenSpec strict：本 Change、unify-change-workspace、render-service-configuration-schemas 均 valid。
- init 新 Current coverage 为 33 capabilities、1474 Scenarios、46 Test Definitions、0 未绑定。沿用 init 的 COVERAGE_SPEC_BASIS；本 Proposed 两个 delta 共 24 个唯一 Scenario 均有 coverage 绑定，保留原 23 项与新增的基线衔接绑定。
- 合并态日志保存于 .test-results/domain-init-merge/，包括 contracts.log、browser.log、board-stability.log、typescript.log、build.log、source-size.log、style.log、copy.log。Core history 未重复执行：合并前 34 项通过及 1 项 ignored 的范围保持，不将其宣称为本轮新增验证。

本轮新增验证是工程合并证据。真实 Provider 正文路径、安装版 Tauri、Human Accept 与本 Change 的 Current 推广仍不在已完成范围内。
