# 返工意见入口收敛验证

日期：2026-10-14。基线：`a24fccdb729f1292dd2aca312a99d27c199d81f9`。用户先确认删除 Evidence 区域独立意见入口，再明确要求“先改 spec，然后实施对应改动”。本轮在隔离分支 `codex/rework-dialog-feedback` 实施，未合入 init，未推广 Current，不推断 Human Accept 或发布。

## 契约与实现范围

先更新 `align-evidence-review-contract` 的 [展示 delta](specs/change-workspace-presentation/spec.md) 和 `simplify-acceptance-controls` 的 [返工 delta](../simplify-acceptance-controls/specs/ready-acceptance/spec.md)，再修改 UI。既有 Requirement 归属未迁移，也未新增平行 Change。

- 删除 `ChangeReviewEditor` 的独立“不同意此结论”按钮、逐项编辑/展开状态和弹窗外保存动作，以及相关中英文文案、专用样式。
- Ready 的整体意见编辑、保存和提交集中在既有返工弹窗；旧逐项意见在弹窗按原需求编号只读展示，保存和提交保留原 payload。
- 复用已有读取、Candidate 校验、命令幂等、保存/返工错误投影与重试；已保存非 Ready 意见仍可读。
- Core、Host、持久结构、数据版本、Accept/返工执行协议均未修改。新入口未增加 Agent 参数或执行步骤。

## 实际验证

| 检查 | 结果与范围 |
| --- | --- |
| 改动前返工弹窗基线 | `ready-rework-dialog.spec.ts` 原有 7/7 通过 |
| OpenSpec strict | 两个修改的 active Change 均 valid=true、issues=[]、exit 0；在改实现前及实现后分别执行 |
| 受影响 Scenario coverage | 展示 Requirement 8/8，批量返工 Requirement 9/9；所有映射存在且在所属主表中唯一，未改 Scenario 身份保留；只替换“不同意证明结论”这一旧入口 Scenario |
| active 归属 | 两个 Requirement 各只有一个 active delta owner |
| 相关浏览器 | 共 14 个不同用例均取得通过证据：首轮 12 passed / 2 failed；修正本轮两个过宽的按钮定位后，2/2 重跑通过。不是一次 14/14，也不是原生或真实 Agent 证据 |
| 浏览器覆盖 | 单一编辑入口、原需求编号与旧逐项 payload 保留、保存及重新挂载/页面重载恢复、取消与重新打开、同 Candidate 后台刷新、R/E 选择与滚动位置、可选/纯空白/仅旧逐项意见、读取/保存/返工失败重试、Done 历史只读 |
| 视觉检查 | 已查看实际浏览器截屏：弹窗为一个整体意见框，下方只读列出旧需求意见，底部保留关闭/保存/提交；仅组件 fixture |
| 旧生产入口扫描 | `reviewDisagree`、`reviewCollapseComment`、`change-review__disclosure`、`change-review__actions` 和中英文旧按钮文案在生产源码中零命中；测试中的否定断言和 Spec 的禁止条款仍保留旧名 |
| Catalog 结构 | 1676 个 Current Scenario、50 个 Test Definition、2 个 Test Set；结构校验通过，`needsMaintenance=50` 原样保留，不表示完整 coverage 通过 |
| Catalog frontend-build | 未通过，原因见下节；前端生产构建与后续产物检查未完成 |

浏览器命令：

```sh
node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts quality/cases/preview/ready-rework-dialog.spec.ts --workers 1 --output .test-results/rework-entry-baseline --reporter=line
node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts quality/cases/preview/ready-rework-dialog.spec.ts quality/cases/preview/readable-evidence-review.spec.ts quality/cases/preview/execution-workspace.spec.ts --grep 'ready-rework-dialog|readable-evidence-review|R and E switches preserve|proof reason expands' --workers 2 --output .test-results/rework-entry/artifacts
node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts quality/cases/preview/readable-evidence-review.spec.ts quality/cases/preview/execution-workspace.spec.ts --grep 'keyboard and narrow|proof reason expands' --workers 2 --output .test-results/rework-entry-retry/artifacts
```

规范命令：`OPENSPEC_TELEMETRY=0 openspec validate <change> --strict --no-interactive --json`，分别选择上述两个 active Change。Scenario 映射、保留和归属由只读检查执行；未修改 Current Catalog 快照来制造通过结果。

## 失败、处理与阻断

1. 初始关联阅读测试暴露已有夹具不一致：`execution-workspace.spec.ts` 仍点击早已移除的“补充整体意见”；`readable-evidence-review.spec.ts` 仍从仓库根的旧 `src/` 装配组件，无法解析 React 和组件。两者都位于本次直接受影响的用例中，已随新弹窗流程适配，并将阅读夹具的 resolveDir 对齐 `apps/desktop`；未删除阅读、滚动或失败恢复覆盖。
2. 第一轮新浏览器用例的“无意见按钮”定位误包含正常 Evidence tab 和原件按钮（4/5 个）。改为明确检查意见编辑框和旧意见操作，保留这些合法阅读按钮；对应两个用例重跑通过。产品实现未因此修改。
3. 第一次 Catalog 构建在执行前拒绝 worktree 的外部依赖目录链接：`Frozen artifact link escapes selected material: @assistant-ui/react`。仅将本任务建立的忽略目录链接替换为独立 APFS 依赖克隆，未修改材料隔离规则。原失败记录：`.test-results/runs/2026-10-14T06-38-16-167Z-4efb3ce2`。
4. 第二次 Catalog 已执行 `pnpm build`，类型检查报告 `apps/desktop/src/lib/desktop.test.ts:121–122` 的 TS2345：字符串 `"request"` 不符合 `acceptChange`/`recoverAccept` 默认 UUID 参数的推断类型。此测试、生产调用与类型检查器相对本轮 HEAD 均无差量。按 AGENTS 的范围约束，未修改此范围外问题。2026-10-14 用户明确选择“保留该失败及原生/真实 Agent 待验，允许仅提交本次改动”；本次据此只收束已授权的入口改动，不把失败记为通过，不修改这两处测试或相关生产 API。回执：`.test-results/runs/2026-10-14T06-42-38-164Z-e5c78178`，步骤 stdout/stderr 保留原错误。Node `v24.15.0`，pnpm `11.5.0`。

Catalog 命令：`node quality/run-test-plan.ts frontend-build --no-report --workers 1`。未以独立构建绕过 Catalog 或将未执行步骤记为通过。

## 证据边界

本轮重新读取 `connectors/catalog/catalog.json`，仍为 `schemaVersion=3`、`connectors=[]`；test 配置使用本机 `127.0.0.1:4873` Registry，`lsof` 未发现该端口监听。未运行原生 App 与真实 Agent 端到端路径，未变更 Connector 发布链。浏览器 IPC fixture 不证明真实持久化重启、原生交互、Agent 回应意见或新一轮正式复核。

Current 中的旧入口条款由本轮明确的 Proposed delta 修改；在获得完整产品证据并完成治理收口前不推广 Current，也不回写历史验证为已通过。

## 工程收束授权

用户的本轮明确允许仅涵盖已列 TS2345 失败及原生/真实 Agent 待验下的独立工程提交，不包含范围外修复、合入 init、Current 推广、Human Accept 或发布。提交前已复核只包含本任务文件，主工作区保持干净；最终提交身份以 Git 记录为准。

## 后续 init 集成（2026-10-14）

入口实现提交完成后，用户进一步明确要求“合并init”。这一指令新增工程集成授权，前文保留的失败及原生/真实 Agent 待验边界不变。

源提交为 `8f432854fc12bba640ec0e22469090758eade3eb`。现场检查期间，`init` 从原基线推进到 `39d80b19ca271da21d6358f67ea9d66ef56b4866`，新增五个“复核跨规则升级保留/统一选源”的提交。因此在本任务隔离工作区先合入该确切目标，再验证组合材料。

- 三个重叠文件为本 Change 的展示 Spec、coverage 与 tasks。前两者修改不同位置，自动合并后复核保留两侧契约；唯一手工冲突为 tasks 的末尾追加，逐字保留两个独立任务节及其待验项。
- 新增本节前核对：本次独有的 13 个文件与源提交一致，目标独有的 32 个文件与上述 init 提交一致；重叠的三个文件差异经审查。本次两个 Requirement 与源提交完整一致，Scenario coverage 分别 8/8、9/9，地址在各自主表中唯一。
- 合并材料上的两个 active Change 再次严格校验：均 exit 0、valid=true、issues=[]。Current 未修改，未解决冲突数为零，diff whitespace 检查通过。
- 合并材料重新执行同一组浏览器用例，单次 14 passed、0 failed，11.1 秒。原始日志为 `.test-results/rework-entry-init.log`，产物目录为 `.test-results/rework-entry-init/artifacts`。这是新增组合验证，不覆盖前文首轮失败与重跑记录。
- 本次未改动目标的 Core/Host 实现，未重跑其完整套件或前端构建；原 `desktop.test.ts:121–122` TS2345 仍作为已知构建失败保留，相关测试、生产调用及类型检查器相对入口实现基线无改动。目标自身已有验证与失败记录保留在 [规则升级修订](review-policy-stability.md)，不转写为本次入口的原生或真实 Agent 证据。

实际浏览器命令：

```sh
node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts quality/cases/preview/ready-rework-dialog.spec.ts quality/cases/preview/readable-evidence-review.spec.ts quality/cases/preview/execution-workspace.spec.ts --grep 'ready-rework-dialog|readable-evidence-review|R and E switches preserve|proof reason expands' --workers 2 --output .test-results/rework-entry-init/artifacts --reporter=line
```

集成提交形成后，只在主工作区仍位于已检查目标、保持干净且可快进时更新 init；实际提交和集成结果以 Git 引用为准。其他 worktree 的既有改动均保留。
