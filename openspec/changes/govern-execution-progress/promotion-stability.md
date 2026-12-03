# 2026-10-17 验收进度与稳定摘要局部 Current 推广

状态：合并前检查点；本次 Current／Catalog 文件施工、独立 CR 最终复核与 root 内容验收已完成。工程提交与 ff-only 以 root 随后 Git 实际结果为准，当前未声明合并 init。用户授权工程合并与 Current 推广，不是产品 Human Accept、原生验收或发布。

## 最终精确范围

| Current capability | 完整 Requirement | Scenario 数 | 原 active Change |
| --- | --- | --- | --- |
| ready-acceptance | 验收进度由真实步骤贯通到最终结算 | 8 | govern-execution-progress |
| managed-execution | 子步骤活动摘要稳定且可按需阅读 | 2 | govern-execution-progress |

两个完整块从 active 原文移交 Current并移除对应 active 块，其余 Current Requirement／Scenario 原字节不变。两个 Change 均不整体归档；验收读取、通用受管执行生成／结算、共享Definition及其他历史正文继续 active。历史验证记录保留原日期语义，入口注记指向本记录。

## 执行内容五项暂缓

独立 CR 与 root 有边界核对发现：现 History 已无 StartupReview／执行记录入口，`execution-workspace.spec.ts` 的既有回归确认该入口被移除；ExecutionDecisions 进入 HistoryEventContent，actionSettled 只呈现事件摘要。既有 [change-workspace-presentation Current“启动记录只投影实际依赖”](../../specs/change-workspace-presentation/spec.md#requirement-启动记录只投影实际依赖) 要求“按 ActionStep.dependsOn 绘制单向分叉汇合”，并有“并行步骤汇合”Scenario，而执行内容 active Requirement 仍承诺已删除入口，不能直接把旧条款提升为 Current。

因此“执行对象跨入口共用真实步骤内容”的完整 Requirement／五个 Scenario 继续 Proposed；domain-content-presentation Current 与 Purpose、该 active spec 全部恢复到施工基线8e3938（保留原已提交共享摘要句）。本轮不恢复入口、不改旧图合约、不扩大修产品；需另行授权治理收口。其五项新增 Catalog binding／basis全部撤回，change-detail-presentation 定义回到基线。另移除 accept-interaction 对“连续与并行活动保持摘要几何”的多余关联，其入口不执行几何用例；该场景精确绑定 preview-browser。

## Catalog、命令与实际结果

复用 `quality/scenarios/catalog.ts` 的 reviewScenarioBasis 与 `quality/catalog/repository.ts` 的 saveCatalog CAS。最终10项 Current Scenario共13条新增关联，missing=0、stale=0、validateDefinitions diagnostics=[]；其余 Catalog 场景关联、既有 basis 与执行命令字段保持不变。静态映射不表示测试已执行或完整证明。

| 检查 | 实际命令／入口 | 结果 |
| --- | --- | --- |
| Current严格校验 | `OPENSPEC_TELEMETRY=0 openspec validate <ready-acceptance／managed-execution／domain-content-presentation> --type spec --strict --json --no-interactive` | 两份推广Current与恢复的domain均valid=true；ready/managed仅长度INFO，domain issues=[] |
| active严格校验 | 同命令，以 `--type change` 验证 `govern-execution-progress`／`unify-domain-content-rendering` | 两份valid=true，issues=[] |
| 精确内容／字节／链接 | `node /tmp/accept-progress-promotion-verify.mjs` | 两块原文一致；1921旧Current场景原样，新增10后1931；38个无关Current文件、其余active与无关Catalog原样；相对链接有效 |
| 精确Catalog维护 | `node /tmp/accept-progress-promote-catalog.mjs` 初次CAS；归集CR后 `node /tmp/accept-progress-promotion-narrow-catalog.mjs` 统一CAS收窄 | 最终10项、13条新增binding；无新增missing/stale，不刷新无关basis |
| 既有Catalog consumer Run | `node quality/run-test-plan.ts change-detail-presentation --no-report` | 0/1，测试未执行；冻结材料链接 `@assistant-ui/react` 逃出selected material，保留环境材料限制 |
| 最小consumer复验 | `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts quality/cases/contracts/change-detail-presentation.vitest.test.ts quality/cases/contracts/change-git-cache.vitest.test.ts quality/cases/contracts/execution-startup-graph.vitest.test.ts quality/cases/contracts/execution-read-merge.vitest.test.ts` | 原4文件／22用例通过；不是Catalog frozen Run成功，也不声称是最终10项全覆盖 |
| Diff | `git diff --check` | 通过 |

原 Catalog失败Run证据：`.test-results/runs/2026-10-17T02-27-02-432Z-fd5dee06/summary.json` 与 `events.jsonl`。日志：`/tmp/accept-progress-promotion-{ready,managed,domain,govern,content}.json`、`/tmp/accept-progress-promotion-{catalog,verify}.json`、`/tmp/accept-progress-promotion-consumer.log`、`/tmp/accept-progress-promotion-minimal.log`。临时验证脚本的git读取使用16MiB maxBuffer，以完整核对既有Catalog。任务生成的空definitions.json.lock仅在saveCatalog返回、writer lease释放且lsof无占用后清理，不提交锁或改ignore。

### 最终10项精确关联

| Capability | Scenario | 既有 Test Definition |
| --- | --- | --- |
| managed-execution | 活动更新保留问题与阅读现场 | accept-interaction, preview-browser |
| managed-execution | 连续与并行活动保持摘要几何 | preview-browser |
| ready-acceptance | Accept 入口展示真实检查 | accept-interaction |
| ready-acceptance | 停止失败和原地恢复保持同一进度 | accept-interaction |
| ready-acceptance | 历史验收保持原计划与已完成效果 | accept-interaction, core |
| ready-acceptance | 基础变化准备与验收明确衔接 | accept-interaction |
| ready-acceptance | 效果完成后等待 Done 结算 | accept-interaction |
| ready-acceptance | 新验收计划稳定先关闭使用者再清理工作区 | accept-interaction, core |
| ready-acceptance | 普通验收逐步显示同源结果 | accept-interaction |
| ready-acceptance | 首次观察即终态仍可查看验收结果 | accept-interaction |

## 集成与证明边界

施工基线 `8e3938d590749f88c8e0781bab0664826b7bbec1`，目标 init `6e680769352b33374c702658c97de67cb3e531a9`。root只读核对51个worktree：31 clean／20含既有改动，目标与本worktree施工前clean，init到修复commit为0/1，其他脏文件与本次范围无路径重叠；未修改或清理这些worktree。最终提交／快进前仍由root复核init未推进。

实现证据延续：浏览器17/17、前端单元6/6、Core Action投影5/5、独立CR新增Core两例通过，Host production library编译通过；见 [verification-stability.md](verification-stability.md)。Core验收18/19旧fixture缺summary失败、Host测试cfg(test)编译阻塞保留，不重复或修复无关基线。此前17/17只有Accept observation hook注入旧revision，Preview夹具直接更新不证明其真实merge owner。

未运行完整Core／Host／frontend build，未执行原生App、真实Agent、真实用户工作区清理或产品Human Accept。静态绑定完整、consumer22/22与当前推广是不同事实；Current推广不补造上述证据，也不表示发布。

## 合并前最终审查

独立 CR 与 root 内容验收完成，三项实质问题已闭环：错误几何关联已移除；旧四类执行入口承诺保留 Proposed；相邻依赖图合约冲突对应的执行内容推广暂缓。未发现阻塞本次两个完整 Requirement 推广的剩余问题。此为合并前内容检查点，root 随后执行 staged 审查、工程提交、复查目标与适用的 ff-only，并以实际 Git 结果报告；本记录不预写这些操作已成功。
