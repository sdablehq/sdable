# 复用的行为依据与验证映射

无新 Requirement/Scenario；不为了保留内部断言造 Scenario。本表关联不是通过证明。

| 权威来源 / Requirement / Scenario | 实施证明 |
| --- | --- |
| Current release-verification / Release 验证将行为绑定到执行 / Test Definition 覆盖产品 Scenario；工程检查没有产品 Scenario | Catalog 关联保持；内部 adapter/reporter 校验归已登记 catalog-integrity 工程策略，结果完整性则直接关联本表 release-verification Scenario |
| Current release-verification / 执行冻结材料并保留真实原子结果 / 运行期间继续编辑 | 从冻结目录实际启动，编辑源工作区后本次材料不变；包解析/构建资源无可变回指 |
| 同上 / 关联与执行状态分离 | 成功、失败、加载错误、collection/unhandled error、empty selection、skip、timeout/cancel 独立保留；多关联不复制数量 |
| Current release-verification / 统一预算驱动并行执行与资源隔离 / 资源等待与取消 | 跨执行器预算、Vitest 内部 workers、排队取消、进程树终止、临时根保留与清理 receipt |
| 同上 / 升级恢复与并行对照 | 同一资源串行，不同副本并行；重复独立 attempts，无 retry 掩盖失败 |
| Current release-verification / 本地报告可独立重建且不混淆执行粒度 / 聚合结果不伪装原子用例；执行记录不完整；不重跑测试即可重建报告 | reporter module/collection 错误不伪造 case；历史 Run 重建不执行；无终态不通过 |
| active scenario-centered-test-workbench / 执行配置独立于测试集范围 / 预算与能力限制执行；增加强度与改变失败策略；取消或总时限耗尽 | 配置写入 Run、重复与失败策略真实生效，不由 fast/full 名字猜测 |
| active scenario-centered-test-workbench / 测试集定义验证范围 / 按行为保存范围 | 原生 filters 只约束已冻结选择；无命中不通过，不复制测试文件 registry |
| active build-test-workbench / 测试工程和正式产物有明确边界 / 新增普通单元测试无需登记文件清单；迁移与产物检查 | 原生 include 发现邻近测试，正式产物依赖检查保留，Playwright/Rust 不误收集 |
| active unify-application-configuration / 配置解析与消费者装配分离；构建入口显式选择并传递环境；构建输入记录有效配置 | 使用 build context owner；配置固化与摘要，不由 fixture 重解释 |
| active unify-application-configuration / 本机测试准备独立于应用启动 | 真实准备独立执行、来自声明依赖，不复用 App 启动的可变结果 |

`guard-test-input-ownership` 没有 specs delta，仅是已知工程归集与设计依据；其中引用的历史路径不当作本轮新权威。introduce-vitest 只提供基础依赖与空配置，本 Change 不修改它。

基线边界：本批主 Agent 实际重算 coverage，full missing 50 / stale 10；fast missing 0 / stale 0；Current 1676 Scenarios。基础提交的 verification.md 已记录全 pnpm typecheck 两处 apps/desktop/src/lib/desktop.test.ts:121,122 request 字面量与 crypto.randomUUID 推断类型不一致。本批未重跑全仓类型检查；只记录其对迁移验收的影响，不扩查或修复。


3.3e保留上述语义映射：Node executor专属case不复制为平行fixture，真实native执行/selection与history reader承担已登记契约；真实stdout expectation失败补入现有native fixture。Catalog当前退役绑定拒绝由repository所属契约证明。其余19文件原行为断言、Rust/Playwright/process和Core/Host single owner保持，旧不完善断言失败如实记录，不倒造Scenario或改写ScenarioBasis。
