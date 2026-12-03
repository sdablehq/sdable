# 验证记录

本轮起始提交 `4af0dc7114f47aed98653d89b0a7b15007fd98c7`，分支 `codex/adopt-vitest`。起始工作树无待保留未提交文件改动。

第一批删除已完成；清单见 inventory.md，施工验证见 deletion-verification.md，父级复验如下。第二批实际结果见 configuration-verification.md；第三批基础检查修复及真实编译证据见 foundation-verification.md。

已知基线：默认 fast 20 Definitions，最近运行 9 passed / 11 failed；最后资源 owner 修正由定向与正式 native-parity 验证。full 50 Definitions、50 missing / 10 stale；UUID 两个类型错误、Rust include! 门禁、UI/Core 未通过与 App/Preview 材料缺失均按各自记录保留。后续每批实际结果追加于此，不改旧 Run。

## 第一批父级验收与独立审查

父级独立执行同一 15 文件选择：13 files passed / 2 failed，72 tests passed / 2 failed，3.05s；原始日志 .test-results/source-deletion-parent-vitest.log。两个保留行为失败与施工结果一致：Draft assert.ok(error) 为 false，visible subscription 的 result.actionExecutions 不可迭代。本批只删除源码约束，未修改失败断言、fixture 或生产行为；按用户既有授权保留失败记录。Rust synthetic parser 2 passed 来自施工实际执行，父级没有冒称重复运行。

OpenSpec validate unify-test-configuration-contracts --strict --json 通过（skip_specs 工程边界）；validateDefinitions diagnostics=[]；quality source boundary 与 git diff --check 通过。Catalog/coverage 原始结果 .test-results/source-deletion-catalog.json，full missing 59/stale 10 与实际删除损失一致。

全新 gpt-6.1-sol 独立只读 CR 审查删除 diff、全仓源码读取入口和 Catalog，无可确认 P1/P2；确认 scenarioBasis、testSets 与 50 Definition 身份未改变。独立审查未重跑测试；历史冻结 Run 保留的源码不算活跃残留。未执行保留的 Playwright/native 套件、完整 Core/Host 与真实 Agent；此工程提交不代表这些范围通过、Current 推广、Ready、Human Accept、合并或发布。

父级测试项目类型检查实际 exit 1，仅保留 apps/desktop/src/lib/desktop.vitest.test.ts:121、122 两处既有 UUID 参数 TS2345，留第三批修复；无新增类型诊断。删除文件和 helper 的活跃引用检索零命中。

第二批完成：全部实际 TS/TSX 已纳入编译，0 uncovered/0 untyped，剩余两处 UUID 错误待第三批；native fixture 28/28、Host history 生产与消费、冻结执行契约通过，浏览器保留失败与材料缺口。独立只读 CR 无可确认 P1/P2，具体命令、分组结果与限制见 configuration-verification.md。

## 第三批父级验收与三批最终集成复查

第三批完成 commandId 类型和 Rust 普通模块装配修复。全量 TypeScript 13 projects / 981 maintained sources、Desktop 6 tests、普通 Host 库编译、private_accept 的唯一 E0603 私有函数拒绝，以及最终 source-size / quality boundary / rustfmt 均通过。两次全新独立 CR 均无可行动 P1/P2；详细编译命令、完整门禁保留失败与最终格式收束见 foundation-verification.md。

父级通过 `startRun({ selection: "fast", report: false, workers: 2 })` 实际执行默认 fast：Run `2026-10-15T07-42-20-059Z-dd6895ac`，2026-10-15T07:42:20.059Z 至 07:53:07.218Z，20/20 Definitions 完成，15 passed / 5 failed；原子用例（case 粒度）342 passed / 5 failed，另有 4 个 step 粒度结果 passed；caseResults 合计 346 passed / 5 failed，无跳过或超时。不将删除测试带来的数量变化表达为原失败已全部修复。

| 保留失败 Definition | 真实现象 | 证据位置 |
| --- | --- | --- |
| chat-activity | 枚举工具注册编译正例 exit 1，期望 0；未修改此编译 probe | enum-mapping.vitest.test.ts:50 |
| definition-review | Draft 分支确认 assert.ok(error) 为 false | draft-branch-confirmation.vitest.test.ts:49 |
| preview-fixtures | Evidence 的 Bindings 数实际 3、期望 2 | preview-fixtures.vitest.test.ts:150 |
| service-runtime | visible subscription 收到的 result.actionExecutions 不可迭代 | entity-read-projection.vitest.test.ts:174 / applicationErrorResults.ts:131 |
| catalog | scenarioBasis 与 Current 文本不一致；未刷新历史基线掩盖差异 | test-catalog.vitest.test.ts |

原始 Run 及其 stdout/stderr、case JSONL 保留在 `.test-results/runs/2026-10-15T07-42-20-059Z-dd6895ac/`。完成摘要另存 `.test-results/config-contracts-fast-final-summary.json`，启动日志为 `config-contracts-fast-final.log`。

冻结材料核对：第二批及第三批相关源码中 257 个文件与该 Run 逐字节一致、无缺失。仅三个文件在 Run 冻结后做了等价 Rust 格式收束及对应首行 guard 登记调整：lib.rs、managed-accept-boundary.rs、check-quality-boundary.ts；已在最终字节上独立复验普通 Host 编译、private_accept、source-size、quality boundary、rustfmt，并经全新 CR。原始比对见 `.test-results/config-contracts-frozen-comparison.json`。不把该 Run 冒称为最终 Git 提交的逐字节全覆盖。

该 fast 未执行完整浏览器、Core、Host、安装 App 或真实 Agent 矩阵。第二批浏览器失败、preview-record 缺少预产物，以及第三批完整 Host 执行门禁/positive fixture 漂移继续保留。Catalog 仍为 fast missing 0 / stale 0、full missing 59 / stale 10；三个提交均不改变 Current、不代表 Ready、Human Accept、合并或发布。
