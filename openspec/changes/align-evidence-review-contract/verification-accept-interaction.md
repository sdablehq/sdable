# Accept 资格与点击闭环：Spec、实施与验证

以下首节为 2026-10-09 的 Spec 阶段原始记录；2026-10-12 的实施与待验边界另节记录。状态：Proposed。

基线：1c501dcbe0b8c86dfcfa36a19e6a5cc4e4a8518c。隔离分支：codex/accept-interaction-spec。修改范围为本 Change 的 proposal、design、tasks、coverage、ready-acceptance delta 及本记录；行为源码、测试、Current 与 Catalog 均未改动。

## 目标与权威边界

按已确认的讨论结论，统一 Accept 资格与原因；进入或重入、相关内部事实变化和点击时查询，取消按钮自身的定时全量检查；外部清理后重入刷新，一次点击内部复检后继续派发；点击立即占用、保持原目标及依据、等待实际交接，失败可见，回传未知不自动重发。保留现有失败重试、Host/Core 写入检查和持久恢复；不新增外部 Git 监听或常驻复检按钮。

本次没有实施上述新行为。Current 的持续投影条文仍是现有基线，新触发语义仅由本 Change 提议替换，不能把 Spec 校验或 Git commit 当作已实现、Ready、Human Accept、Current 推广或发布。

## 已执行检查

| 检查 | 实际入口与范围 | 结果 |
| --- | --- | --- |
| OpenSpec 严格校验 | 使用主检出暂存的 OpenSpec 1.10.0 CLI，工作目录为本隔离检出，环境 OPENSPEC_TELEMETRY=0；执行 validate align-evidence-review-contract --strict --no-interactive | exit 0；Change is valid。完成语义措辞收束后复验同样通过 |
| Proposed Scenario 映射 | 临时只读 Node 脚本逐一解析本 Change 所有 specs 的 capability / Requirement / Scenario，并与 coverage 表核对 | 178 个 Scenario，178 个唯一键，缺失 0、重复 0 |
| 修改范围与场景保留 | 临时只读 Python 脚本以 git show HEAD 读取基线并比较 Requirement 块和 Scenario | 未触及的 4 个 Requirement 块原样保留；旧 active preflight 的 9 个及 Current preflight 的 7 个 Scenario 均保留；Current 写入边界的 5 个 Scenario 原文保留 |
| 历史证据与待验边界 | 比较原 proposal、design、tasks、coverage，独立检查本次 coverage 段 | 历史内容保留；新增完整映射 23 行均为未实施 / 未执行，没有继承旧 PASS |
| Current Catalog 结构与状态 | 只读调用 quality/catalog-preflight.ts 的 validateCatalog，输入现有 definitions.json 与 inspectCurrentScenarios | 正常返回；1568 个 Current Scenario、44 个 Definition、2 个 Test Set、needsMaintenance=36 |
| Current / Catalog / 行为隔离 | git diff --exit-code HEAD -- openspec/specs quality apps crates src-tauri | exit 0；没有变更 |
| 新增文档链接 | 临时只读 Python 脚本检查本次新增本地链接的文件及 Markdown 标题锚点 | 8 个链接，缺失 0；未将既有历史产物链接混入本次检查 |
| 差异格式 | git diff --check | exit 0；无 whitespace 错误 |

Scenario 数量从基线的 164 增至 178：改名后的资格 Requirement 增加 5 个场景，写入边界完整补入 Current 的 5 个场景并新增 4 个点击场景。改名通过 RENAMED 与完整 MODIFIED 表达，不删除未改场景。

Current Catalog 的 36 项 needsMaintenance 仍为既有状态，相关输入与代码相对基线均未改变。本次只做结构和漂移状态读取，没有运行 Catalog Test Set，也没有扩展调查或修复这些项目；正常返回不表示完整 Catalog 通过。

## 未执行范围

没有新增或运行行为测试，没有运行 Core/Host/前端构建、真实 Agent、原生 App、真实 Accept 或恢复。历史执行失败与证据缺口仍由原记录负责。新增行为和后续验证保留在 [tasks.md](tasks.md#accept-资格与点击闭环2026-10-09) 与 coverage.md（内部记录未随公开源码发布） 中，不能以本次文档检查替代。

实施前须复核 Current、active delta 与代码现状；后续 Current 推广须完整合并已成立 Requirement 并清理本 delta。本次不执行推广、合并或发布。

## 2026-10-12 实施与验证

用户已授权按本 Spec 施工，使用独立 worktree 的 gpt-6.1-sol 子 Agent，集成后由新上下文子 Agent 独立 CR，再在没有未解决的本次问题时合并 init。工程基线为 init `54fb10a0f04c82e15a90bd250d16060f61c0567e`；先合入 Spec 提交与该基线，形成 `4840f3b75847e93c7b30de076136c672202cb56e`。本记录不代替 SDable 内的 Human Definition、Accept 或发布事实。

本次继续沿用同一 Core capability、Host AcceptPreflight、既有通知和 per-Change 操作占用。资格投影新增只读的 `operation` 与 `acceptanceBasis`；指纹绑定既有精确呈现依据和作用域，恢复时还绑定原计划身份。新 Accept 与恢复入口必须回传该依据，Host 在接纳/计划事务边界核对；没有新增持久实体、格式迁移或 Agent 填写步骤。

### 已取得的分层证据

| 层次 | 入口及材料 | 实际结果 |
| --- | --- | --- |
| UI 定向 | 子 Agent 独立 worktree，生产组件、共同 owner、dispatcher 与命令适配器；Host 查询/命令为可控 fixture | 初批 8/8、通知作用域补充后 9/9 PASS；覆盖重入、布局和提示、重复点击、后台竞争、Revision/basis 改变、跨 Project/界面切换、原结构化错误与未知结果只读 |
| UI 静态 | 子 Agent `node quality/typecheck.ts` | PASS：13 projects / 798 maintained sources |
| 集成 Catalog | `startRun` 选择 frontend-build、accept-interaction、change-lifecycle、action-resolution、openspec，workers=2；Run `2026-10-12T06-49-08-686Z-7219d02a` | frontend-build 3/3 PASS，accept-interaction 8/8 PASS，action-resolution 3/3 PASS，openspec 1/1 PASS；change-lifecycle 24 PASS / 2 FAIL，Run 总体 failed |
| 原生验证接线 | 复用 `evidence-review-live-native` 的真实 worker/reviewer/Ready 与原生 driver；新增独立 Catalog `accept-interaction-native` 显式启用两个 opt-in | helper 静态语法与严格类型检查通过；执行结果待下文登记，静态通过不代表原生/Agent/Accept 已通过 |

集成 Catalog 的冻结材料、case receipts 和完整输出保留在 隔离施工 worktree 的 .test-results/runs/2026-10-12T06-49-08-686Z-7219d02a/ 目录。环境准备使用隔离 worktree 的 offline frozen pnpm install、标准 `prepare:runtime`、`quality:setup` 与 `build:preview:tauri`，没有将主工作区源码 symlink 成测试材料。Playwright 使用已安装浏览器缓存；完整前端构建由 Catalog 执行，类型检查包含新增原生 helper，共 799 个 maintained sources。

### 本轮保留的附带失败

- `quality/cases/contracts/change-deletion.test.ts` 的读取 helper 将 `"../../.."` 与 `"apps/..."` 直接拼接，实际解析为 `quality/..apps/...`，文件不存在；测试在装配时失败。
- `quality/cases/contracts/change-action-parity.test.ts` 将外部依赖 bundle 写入根 `node_modules/.tmp/done-actions-tests`，该位置解析不到 React，报 `Cannot find package 'react'`，尚未执行 Done 的断言。
- 两个测试文件及 workspace 依赖配置相对本轮 init 基线均未修改。本次只作相关性和阻塞程度所需的最小检查，不修改断言、跳过用例或扩展修复范围；完整 Run 的 failed 状态保留。
- 原 Current Catalog 的 36 个 maintenance 项仍为基线状态。上述本轮所选 Definition 在执行前的 Scenario binding 无 missing/stale；这不表示全 Catalog 已收口。

### 原生待验与 Current 边界

原生环境准备检查发现 test 配置的 Registry http://127.0.0.1:4873 不可达（curl exit 7），仓库 connectors/catalog/catalog.json 为 schema 3 且 connectors 为空。尚未启动本轮真实 App、Provider 或 Agent，也未执行真实 Accept。2026-10-12 用户明确选择“先完成代码与 CR，保留原生待验”；本轮不准备或发布新的 Connector 交付环境。

A4 helper 已接线但仍未执行。它操作真实 Agent 形成的最后一个 Ready Change，不能证明多卡片身份隔离；真实执行失败、未知回传和未完成 Accept 恢复也明确未验证。Current 暂不推广，对应完整 delta 与推广任务继续保留，代码合并不代表能力已经成立。

### 独立 CR 统一清单

全新上下文的三个 gpt-6.1-sol 子 Agent 分别只读审查 Host/Core、UI 点击链和 Catalog/原生证据。首轮确认以下三个本次 P2，按共同责任边界修复；无关历史失败继续保留。

| 问题 | 触发与证据 | 根因、责任边界与状态 |
| --- | --- | --- |
| CR1 无关 Session 引发全量资格检查 | Turn admission、settlement、queue mutation 仍发 Project-wide Change 通知，新 Accept consumer 据此刷新同 Project 全部 Ready | 真实生产者已有 Session subject / ActionExecution 身份却未传递资源作用域；只收窄该因果链，真正共享 Prepared / Git 事实保留广播；修复完成，独立复审无剩余本次 P1/P2 |
| CR2 暂停后漏读及批处理丢作用域 | refresh 在普通读取暂停时跳过，暂停通知被丢弃，恢复只发 visibility；React effect 只看到最终 signal | 在既有 subscriptions 保留实际失效作用域，恢复时重放；Accept 直接逐通知消费并仅补延期的显式进入读取，不把 focus / visibility 变成全量查询；修复完成，独立复审无剩余本次 P1/P2 |
| CR3 原生 HEAD 断言错误 | helper 将 Done 后目标 HEAD 与点击前 workspace HEAD 比较，但生产 Accept 会 squash 为 integration commit | 后置条件已改为读取持久 CommitWorktree 结果，并核对 parent、tree、branch 和 clean；静态通过，独立复审无剩余本次 P1/P2 |

### CR 后实际验证与复审

- Core acceptance 定向 7/7、Host acceptance 定向 11/11 PASS；Host 真实持久 fixture 调用完整资格读取和事务接纳 helper，覆盖 pending review、空/Prepared/settled 回执、删除 workspace 后 finalization 资格、原计划 revision 变化与过期 basis 无部分接纳。
- CR1 使用真实 SessionStore 和 Tauri 事件监听验证共同 producer：1/1 PASS；既有 queue 4/4、submission 9/9、receipt 2/2 PASS。接线由编译和 diff 复核；没有新增完整 send/queue 调度端到端 fixture。
- CR2 在既有生产组件 fixture 接入真实 subscriptions 与 readAdmission：11/11 PASS，覆盖暂停首次进入、同作用域去重、多 Project/Change 重放、同批 Change/Session 通知、离开后不补读、空恢复与心跳不全检；类型检查 13 项目 / 798 源 PASS。该数字属于 UI 子 worktree，集成分支还包含原生 helper。
- CR3 helper 语法和严格 TypeScript 检查 PASS；通过既有 get_change_projection 的持久 AcceptProgress 核对 CommitWorktree / FastForwardDestination 结果，保持真实按钮派发。原生仍未执行。
- 三个独立 reviewer 在集成代码 3a4725296 上复审，分别确认 CR1、CR2、CR3 已消除，未发现剩余本次 P1/P2。复审是只读代码与测试内容审查；没有将引用的测试结果冒充 reviewer 重新执行。
- 最终只读治理检查：OpenSpec strict PASS；active 168 个唯一 Scenario、缺失 0、重复 0；4 个未触及 Requirement 块、旧 preflight 9 个及 Current 写入边界 5 个 Scenario 均保留。Current ready-acceptance 与 init 基线字节一致。Catalog schema/contract 诊断 0，1622 个 Current Scenario、49 个 Definition、2 个 Test Set，既有 maintenance 36；源码行数检查 PASS，3 个既有声明目录例外未放宽。

### 最终 Catalog 与工程收口

| 冻结 Run / 材料 | 实际执行 | 结果与限制 |
| --- | --- | --- |
| 2026-10-12T07-07-01-418Z-d7f3ec31 / 609dedbda，含当时未提交 Catalog 定义 | Catalog core、frontend-build、accept-interaction、openspec，workers=2 | Core Rust 759/759 PASS、2 skipped；Host Rust 1023 PASS / 1 FAIL、68 skipped。core Definition 总计 1783 passed / 1 failed / 70 skipped；失败后剩余步骤未执行，整个 Run 为 failed。前端构建 3/3、Accept 9/9、OpenSpec runtime 1/1 PASS |
| 2026-10-12T07-27-40-514Z-db06083d / 3a4725296，含三个 CR 修复与最终 Catalog | Catalog frontend-build、accept-interaction、openspec，workers=2 | Run passed：前端构建 3/3、Accept 11/11、OpenSpec runtime 1/1 PASS |
| 最终集成工作区 / 3a4725296 | node quality/typecheck.ts、OpenSpec strict、Scenario/保留审查、source-size 与 diff 检查 | TypeScript 13 projects / 799 maintained sources PASS；严格校验、168 个 active Scenario 映射、Current 保留及行数门禁 PASS |

完整 Core/Host Run 冻结于 CR 修复前；CR 后 Host 作用域变更通过所属子 worktree 的真实 producer 与相关链路定向测试，并在集成分支独立复审，未宣称对最终 HEAD 再跑了一次完整 Host。最终前端 Run 则实际冻结三个 CR 修复后的集成材料。各 Run 的 source digest、原始输出和 case receipts 保存在隔离施工 worktree 的 .test-results/runs/ 对应 ID 下。

完整 Run 新保留的失败是 apps/desktop/host/src/commands/change_execution/tests.rs:74 的 compensation_removes_only_the_still_unbound_expected_workspace_and_retries_absence，实际返回 ManagedPathOutsideRoot，发生在既有工作区删除补偿。该测试、change_execution 生产调用链、workspace_resolution 与 Core git_material 相对 init 基线未改动；本轮仅检查相关性，未修复、未跳过、未重跑以掩盖失败。根本原因尚未完成确认；不把整套 Host 或 core Definition 写为通过。该 Definition 在 Host 步骤停止，后续 authority-description、Node 协议/错误测试、Host build、Preview/service-runtime 及集成测试步骤未执行，本次不将它们算作通过。

施工期另保留一个非目标路径问题：为资格读取测试准备跨事务 Project-wide settled receipt 时，已有 update_project_effects 在存在 WorkSet 的项目中报 Work state changed or was not fully loaded for this scope。该路径不属于本次只读资格 owner；未修复或继续根因调查。最终资格用例分别建立真实 Prepared 与已 settled 的持久 fixture，并在各自生产 update_authority 事务中创建/结算，仍验证真实读取选择；没有宣称跨事务 Project-wide 结算通过。

两项先前 change-lifecycle 装配失败继续保留。本次 Accept 相关定向与最终前端验证通过、三个独立 CR 问题全部复审关闭；上述非本次路径失败和 A4 原生待验不被隐藏。工程提交只收束本次文件，init 合并须复核目标 HEAD、工作区及祖先关系；合并事实由 Git 记录，不代表 Current、Human Accept 或发布。
