# 验收检查清单 Current 推广与 init 集成

2026-10-15，用户在实现提交 `920f27b88`（先行 Spec `b8c2e36fc`）后明确要求“合并并推广”。此前已明确允许保留五项基线交互失败、四条既有构建类型错误、Host include! 检查失败及原生／真实 Agent 未验证，仅做工程提交；本次新授权将范围扩展为代码集成和本条款的 Current 推广，不授权修复这些附带问题，也不将失败改成通过。

## 材料与语义合并

- 功能分支与初次目标的共同祖先为 `e8ec57bed78107733dd905914a67858a7fc2b9f2`。
- 检查目标时，init 的并发配置文档已提交，工作区干净，HEAD 为 `75a5b8f286b2a5900700cd69cb289600f63fdd71`。
- 在原隔离工作区以 `git merge --no-ff --no-commit` 集成该目标；唯一代码冲突为共享 CheckList。
- 保留目标的 orientation、单一 StatusListEntry 投影与横向错误详情；本轮 expandable 只扩展竖向诊断阅读。默认竖向与横向既有行为不变，其他目标文件保留原文。没有复制第二列表、错误 owner 或资格读取。
- summary 与数据兼容问题继续由其他上下文处理，不在此次集成范围。

## 完整 Requirement 与 coverage

“验收检查保留来源与可处理诊断”完整 Requirement / 12 Scenario 从 active delta 原文移入 [Current](../../specs/ready-acceptance/spec.md)。原五项诊断与新增七项交互全部保留；当前其余条款不改，active 只移除这一完整块。`simplify-acceptance-controls` 剩余返工意见、验收互斥 2 Requirement / 22 Scenario，继续 active，未整体归档。迁移前完整字节保存在本地忽略目录 `.runtime/pinned-checklist-promotion/`；提交 `920f27b88` 亦保留原始 delta。

新增七项映射至既有 `accept-interaction`；该 Definition 执行生产 UI、共同 owner 与受控 Host fixture。使用既有 `reviewScenarioBasis` 仅维护这七项，再经 `saveCatalog` 的 revision CAS 发布。其他 Definition、testSet、scenarioBasis 与目标保持一致；不改历史 Run。

| Current Scenario | 对应最小浏览器证据 |
| --- | --- |
| 就近清单替代独立详情入口 | pinned checklist…；旧入口扫描 |
| 固定清单支持键盘与持续阅读 | pinned checklist…；窄屏几何、键盘及外部焦点 |
| 逐项展开保留完整领域事实 | expanded checklist…；outer failure without report… |
| 复制检查诊断沿用脱敏与失败反馈 | expanded checklist…；成功、失败及手动复制脱敏 |
| 失败重试与恢复在同一清单收束 | failed retry remains single…；失败历史观察与成功清除 |
| 检查清单按作用域隔离阅读状态 | failed retry remains single…；outer failure without report… |
| 清单阅读不改变资格或触发验收 | pinned checklist…；review edits do not block Human Accept（键盘 Enter 复检并提交） |

原五项 Scenario 的 UI 投影已有本轮消费者检查，但真实生产者及完整路径未在本次重新证明；不将七项 UI 绑定扩写成这些生产者行为的全覆盖。原五项保留精确绑定缺口及待维护状态。Catalog 可执行、basis 已维护均不表示测试通过或原生／Agent 已验收。

## 本次验证

实际 Catalog Run 为 `2026-10-15T08-54-54-576Z-cca86bf1`，冻结材料摘要 `abe5a9f4f5722e2ca98304c843340378b79a2bd09454ce1b28e2e1ee3f095381`。主 Agent 将 22 个受影响的 UI、测试、Current 与 Catalog 路径（含已删除入口）与 `material/source` 逐字节比较，全部一致；随后仅补充本记录及任务状态。原始结果见本地 [Run summary](../../../.test-results/runs/2026-10-15T08-54-54-576Z-cca86bf1/summary.json)。

复用已安装 SDK 与 Chromium 缓存，在 `application-build-context.ts --env test run` 下调用既有 `startRun({selection:"full", definitionIds:["frontend-build","accept-interaction","horizontal-status-lists"], workers:2, report:false})`；没有新增或修改 Runner。

| 检查 | 实际结果 |
| --- | --- |
| Catalog horizontal-status-lists | 9/9 passed，横向几何、原因详情与既有交互保持 |
| Catalog accept-interaction | 53 passed / 5 failed；本轮六项关键回归全部 passed |
| Catalog frontend-build | failed；相同四条类型错误，未进入生产 bundle 与后续产物检查 |
| 指定 Current 与剩余 active delta strict | 均 exit 0；完整 Requirement / 12 Scenario 与提交 `920f27b88` 原文一致，Current 其余 11 Requirement 原文保留 |
| 全仓 OpenSpec strict | 110/111 通过；Current 39/39 通过，active 71/72 通过 |
| coverage 入口与 Catalog 结构 | exit 0、结构诊断为空；七项新增绑定无 missing / stale |
| 范围与链接 | 42 个来自目标的无关文件逐字节保留；其他 Current Spec 与目标一致；35 处本次内部链接有效；diff --check 通过 |
| 独立 CR | gpt-6.1-sol 独立上下文只读复核合并、完整条款、Catalog 及证据界限，无新增可行动发现 |

五项交互失败的名称与上轮最终 Run 逐项相同：

- ordinary click blocker sends no command; changed basis ends visibly without retargeting
- a new visible revision rejects the old click instead of silently rebinding it
- a new revision cannot authorize a late preparation
- basis-change fact cannot waive a changed original acceptance basis
- a visible revision invalidates an already presented preparation

上轮已在未改生产源码基线实际复现五项失败，本次不重复扩展调查。构建四条错误也与上轮日志逐行一致：`desktop.test.ts:121,122` 的 UUID TS2345，`settings-startup.test.ts:7` 与 `setup-guide.test.ts:18` 缺少 checks 的 TS2741；详见原实施验证（内部记录未随公开源码发布）。Host `lib.rs:658 include!` 的既有 source-size 失败沿用已记录结果，该文件没有本轮差量，未重复执行已知失败检查。

全仓 OpenSpec 唯一失败仍是 `align-evidence-review-contract` 遗漏 Current 的“不同意证明结论”Scenario；对应 delta 与 Current 均和目标逐字节一致，目标已有推广记录保留同一失败。本次不修复该范围外条款，也不绕过其失败。

全仓 Current 从 1742 增至 1754 个 Scenario。Catalog projection 含 10 个已移除身份，共 1764 行；待维护从 139 增至 144，缺少可执行绑定从 107 增至 112，正好为此次完整移交的原五项生产者 Scenario。七项新交互的 basis 与绑定已维护；其他行的维护状态逐项保持与目标一致。Run 所选 Definition 仍含四个既有 stale 身份，其中没有本次七项；不为全绿刷新旧 basis。

严格校验、coverage、完整条款、Catalog 和冻结材料核对原始审计保存在本地忽略目录 `.runtime/pinned-checklist-promotion/`。Catalog CAS 生成的 `quality/catalog/definitions.json.lock` 为稳定写租约侧车，进程退出后 `lsof` 未发现持有者；保留在本隔离工作区且不纳入提交，不把文件存在解释为活动锁。

## 保留边界

原生 App、真实 Agent/Provider、真实 Accept 与 Human Accept 未执行；本轮属于外部手工工程操作。Current 推广和 Git 合并不构成发布，不补足实现验证记录中的失败或证据缺口。最后仅在 init 干净、目标未发生未处理推进且可快进时执行 `git merge --ff-only`；实际更新身份以 Git 记录为准。
