# Evidence 摘要与当前材料阅读的实施验证

日期：2026-10-13。施工基线为规范提交 `160e3d35b450ac147893490cf211027670291b8f`，对应 [设计](design-evidence-reading.md) 和 [逐 Scenario 映射](coverage-evidence-reading.md)。本记录只描述本轮新增行为；此前 Change 的任务状态和历史验证结果不作为本轮通过证据。

用户已授权按该 Spec 实施、由 `gpt-6.1-sol` 子 Agent 施工、完成后启动独立上下文 CR，并由父上下文协调工程验收。后续明确选择“先完成代码和 CR，记录真实 Agent/原生待验”，并指示“不需要进行 catalog，cr 无误后便可合入”。本轮因此保留必要定向验证，取消完整 Catalog；工程合入仍以独立 CR 和 Git 状态为准，与 Current、Human Accept 和发布保持独立。本次没有执行真实材料清理。

## 文件与责任边界

| 范围 | 唯一施工 owner | 共享契约 |
| --- | --- | --- |
| Core、当前材料投影、实际存储转换及邻近测试 | Core 子 Agent | 新提交 summary 必填；历史明确缺失；当前 admission 退役；历史、回执和 Accept 依据按真实版本保存 |
| Host、工具 Schema、Capture、正式复核、Agent 材料目录及共享证明提示词 | Host 子 Agent | 使用 Core 的 summary 校验和错误身份；不创建第二套适用规则 |
| 前端类型、共享阅读组件、历史展示和本次浏览器用例 | UI 子 Agent | 只消费权威投影；摘要不从原文推断；旧资格标记不回到当前视图 |
| 隔离集成、原生 fixture/观察脚本契约适配、coverage 和 CR | 父上下文 | 验证命令、结果与真实层证据分别记录；按用户指示不执行 Catalog |

各施工分支从同一规范提交创建；Core 契约先收束，Host 再适配完整存储和模型提交，父上下文按依赖顺序集成。当前使用既有 ReviewInput、StorageUpgradePackage、历史事件、DocumentTabs、Disclosure、原件读取和正式复核 Popover，不引入解绑生命周期或材料清理控制面。

## 同一调用链的问题归集

| 问题 | 原因及统一处理边界 | 验证目标 |
| --- | --- | --- |
| 原文截取代替作者摘要 | 提交、持久模型和读投影缺少作者 summary；在 Core 输入 owner 校验并由 Host/UI 同源消费 | 合法、非法、历史缺失、原件 hash 不变、完整原子保存 |
| Capture 与内联重试漏比摘要 | Host 既有回执早返回只比较原件和 Binding | 同身份同摘要回读原结果；变摘要冲突；旧材料继续通过既有只读目录定位 |
| 旧字段影响历史转换和摘要身份 | 已登记转换曾使用可变的当前 Evidence/Review 类型；当前删除字段会改变历史 shape | 冻结真实历史类型；唯一相邻转换；保留历史 payload、回执 payload/hash、Accept 依据及原件引用 |
| 当前资格与历史事实混列 | admission 旧逻辑和 UI 二次分组仍存在 | 删除当前字段与可达旧入口；ReviewInput 同源选择；旧关联不变成未关联 |
| 复核入口重复 | R 下列表与既有码摘要/reviewer/历史读取承载同一结果 | 删除专用列表和 Dialog；同一正式记录仍可读，失败和旧结果保持独立 |
| 历史转换按字段名递归识别 | 递归转换可能碰到合法诊断 JSON 的同名字段 | 转换只沿稳定历史类型的明确路径执行，同名诊断字段保持原样 |
| 历史截取被误认作图片引用 | 实际旧截取可与资源引用具有相同文本形状，通用字符串搬迁越过 Evidence 内容 owner | 仅搬迁真实 image.content；摘要、诊断及原始历史事实保持原值 |
| 旧工作快照晚于既有历史快照 | 已登记旧来源可能保留较新的正式结果及独立历史 stream，但已无 Change 行 | 版本化历史导入保存真实缺口，不按同一会话跳过、不伪造 Change、Human 或发生时间；当前写入要求不放宽 |
| 合并目标已登记相同后继版本 | 并行基线的 Action 10→11 先于本次 Evidence 步骤进入 init | 保留已有步骤身份和输出，本次顺延 11→12；直接来源、多步、失败重启和二次打开分别验证 |
| 旧 Action 被当前类型重新解释 | 新基线给 Action 增加 sourceCommandId，历史 canonical 检查不能依赖变化的当前类型 | 在 Action 历史 owner 冻结旧格式，显式旧读取投影未知值；12 只规范明确 11 格式的物理编码，不改历史字段或原始事实 |

## 验证记录

首轮施工已提交并通过下列定向检查。独立 CR 与随后推进的 init 整合分别记录；首轮通过结果不冒充合并后版本已统一重跑。

| 工程提交 | 内容 |
| --- | --- |
| `160e3d35b` | 本轮 Proposed Spec、设计与 Scenario 映射 |
| `87a919e37`、`a3199ec5f` | UI 作者摘要、共享阅读、旧入口删除和真实滚动检查 |
| `48167ec05` | Core 摘要契约、当前集合、冻结旧事实与相邻转换 |
| `9deedfd26` | 契约 fixture 和原生观察脚本适配 |
| `08a26987c` | Host 工具/提交/Capture/正式复核与共享 prompt |

以上为隔离集成分支中的提交。原施工 Core 提交为 `555ef59af`，Host 提交为 `c6f806240`；cherry-pick 后身份不同，文件内容与对应工程边界一致。

### Core 与 Host 定向执行

Core 执行前先通过 `cargo test -p sdable-core --lib --no-run` 编译发现。随后实际运行 `target/debug/deps/sdable_core-51b781285279ce4b <filter> --nocapture`：

| filter | 实际通过数 |
| --- | ---: |
| `evidence::` | 34 |
| `change_read_projection::` | 3 |
| `change_history::` | 26 |
| `storage_compatibility::project_layout_v4::` | 5 |
| `storage_compatibility::project_layout_v5::` | 5 |
| `storage_compatibility::project_layout_v8::` | 9 |
| `storage_compatibility::project_layout_v10::` | 2 |
| `storage_compatibility::project_layout_v11::` | 3 |
| `authority::decisions::` | 3 |
| `authority::creation_repository::` | 10 |
| `authority::repository::tests::history_contract::` | 4 |

最后在与 `555ef59af` 一致的源码上运行 `cargo test -p sdable-core --lib project_import::`，重新编译并通过 14 项。合计 118 个不同用例；前 104 项通过后，最后源码变更限于 import 未知字段保留、冻结 receipt 原件校验及 Review 注释，不能写成 118 项在最终版本统一重跑。上述 `project_layout_v11` 是本分支首轮 Evidence 转换，随后与 init 的版本整合另列。

Host 从仓库根通过 `node tooling/build/src/application-build-context.ts --env test sequence` 注入测试环境，序列中的命令以 `--then` 分隔；实际 Cargo 命令为 `cargo test -p sdable-desktop --lib <filter> --no-default-features -- --nocapture`：

| filter | 实际通过数 |
| --- | ---: |
| `commands::candidate_gate::tests` | 1 |
| `commands::capture_evidence::tests` | 5 |
| `commands::evidence_review` | 26 |
| `commands::agent_context` | 4 |
| `commands::change_history::tests` | 2 |

共 38 个不同用例，正常 Host lib test 编译通过。目录 fixture 曾把 Stage 写为 `running`，实际契约为 `Running`；修正本次 fixture 后相关 4 项通过。未修改生产枚举或放宽断言。Core/Host 实际结果保留在执行工具 stdout，没有独立日志目录；测试装配或编译成功不代替上表实际执行。

### 基础与浏览器检查

已取得的本轮独立检查：

- `node quality/typecheck.ts`：13 projects、812 maintained sources covered，通过。首次暴露两处 contract fixture 缺 `reviewSummary` 与一处未使用的 `Page` 导入；只适配本次契约后复验。
- `node --test quality/cases/contracts/change-detail-presentation.test.ts`：14 passed。
- 两个 Change 的 OpenSpec `validate --type change --strict --json --no-interactive`：均 valid=true、issues=[]；coverage 解析确认 22 个 Requirement、107 个唯一 Scenario 地址与本轮完整 delta 精确对应。这是映射检查，不是 107 个产品测试通过。
- `node quality/checks/check-source-size.ts`：在 `08a26987c` 集成内容上通过，默认上限 1000 行，3 项既有声明式例外没有改变；所属 Rust 文件格式与 `git diff --check` 通过。
- UI 子任务执行 24 个不同定向浏览器场景：20 个共享摘要、原件和 reviewer 场景，1 个四种材料阅读场景，2 个历史版本场景，1 个真实滚动往返场景。正式结果 6 项后续复验与前述 20 项重叠，不重复计数。
- 滚动检查通过真实 pointerdown/keydown 采样验证：E1/E2 外层位置为 290/404，内层为 80/60；R1/R2 外层位置为 120/100，R2 内层为 45，允许 2 CSS px 误差。返回后保留 E2 选择和展开状态，原件实际读取 3 次。此结果属于浏览器生产组件夹具。

UI 的实际命令使用 `application-build-context.ts --env test run`，Playwright CLI 来自 `quality/node_modules/@playwright/test/cli.js`，配置为 `quality/playwright.config.ts`，单 worker。四文件整组从 `apps/desktop` 执行 `readable-evidence-review.spec.ts evidence-original.spec.ts evidence-review-entry.spec.ts evidence-review-result.spec.ts`；从仓库根执行 `execution-workspace.spec.ts --grep 'evidence tabs show four types'` 及 `change-history.spec.ts --grep 'historical material|schema 3'`；滚动补验从 `apps/desktop` 执行 `readable-evidence-review.spec.ts --grep 'retain actual outer'`。各次 stdout 为实际工具回执；默认 Playwright JSON 会被后一次运行覆盖，不能把最后一个报告冒充全部 24 项。

两项 `execution-workspace.spec.ts` 的旧整体意见检查仍失败于等待“补充整体意见”。起点 `160e3d35b` 已有相同断言，且当时的 `ChangeReviewEditor` 已把整体意见放在 `dialogOpen` 内；这是源码不一致证据，本轮没有实际重跑起点，不能宣称取得基线运行失败。保留断言和失败，不修改无关产品流程；其后未到达的滚动断言不算通过，新增最小滚动检查单独提供本轮证据。Catalog 浏览器入口既有限制见 [此前记录](verification-code-review-summary.md)；本轮按用户后续指示取消 Catalog，浏览器按上述定向入口执行，未执行的完整套件和生产构建不记为通过。

原生观察脚本已按本轮入口契约改用现有代码摘要和 reviewer Popover，保留精确 Review、草稿/附件、键盘、原件读取失败与重试检查；脚本适配和类型检查均不证明原生执行通过。

原生数据生产 fixture 通过 `node quality/fixtures/evidence-review-native-fixture.ts <workspace> .runtime/evidence-reading-fixture .runtime/evidence-reading-target` 离线编译成功；未执行生产器、没有新建真实 Project，也没有启动 App。

## 独立 CR 与目标整合

在完整实现冻结为 `08a26987c` 后，启动两个无施工历史上下文的 `gpt-6.1-sol` reviewer，分别审查 Core/存储恢复和 Host/UI 全调用链。两者均报告 0 项可操作的本次引入缺陷；CR 为静态只读检查，没有运行 Catalog、原生 App 或真实 Agent。

合并前复查发现 init 已从 `d58d9a5af` 前进至 `68975b10d`。该基线新增受管执行并已登记 Action 的 layout 10→11；与本分支 Evidence 10→11 的冲突在隔离分支整合。保留已合入的 10→11 身份，将本轮 Evidence 转换顺延至 11→12；Human Capture 摘要通过新的领域写入 owner 传递。相关适配、证据与基线失败在 `766d11e4c` 工程提交收束。

随后 init 的 Preview worker 增量 `690fc6126` 无冲突纳入隔离分支，提交为 `13c93123`。该笔没有 Core/UI 改动，也未覆盖本次摘要 owner。最终差异独立 CR 以 `690fc6126..13c93123` 为边界，在两个新的 `gpt-6.1-sol` 上下文中执行；不能由首轮 CR 推断最终结论。

最终两个 reviewer 均报告 0 项证据充分、可操作的本次新增缺陷。存储 reviewer 覆盖摘要原子校验、当前选择、11→12 与历史步骤串联、冻结格式、旧导入及命令/Accept 恢复；流程 reviewer 覆盖工具 Schema/能力目录/prompt、Host 领域提交和重试、DTO/UI/历史及旧入口删除。两者均未改文件或运行测试，结论仅支持静态差异审查，不代替运行证据、真实 Agent、原生、Human Accept 或发布。后续文档收束不修改上述已审行为源码；init 合入状态以 Git 引用为准。

### layout 12 与领域 owner 的合并验证

以下验证的精确源码基础为父分支 `08a26987c`、待提交合并目标 `68975b10d` 及本轮合并适配。验证完成后又观察到 init 前进至 `690fc6126`（Preview worker 材料路径与日志修复，无 Core 改动）；该后继增量不冒充已经在下列执行中验证。

Core 正常测试编译通过。实际使用 `cargo test -p sdable-core --lib --no-run`，再运行 `target/debug/deps/sdable_core-51b781285279ce4b <filter> --nocapture`，结果如下：

| filter | 通过数 |
| --- | ---: |
| `storage_compatibility::project_layout_v11::` | 3 |
| `storage_compatibility::project_layout_v12::` | 3 |
| `storage_compatibility::project_layout_v4::` | 5 |
| `storage_compatibility::project_layout_v5::` | 5 |
| `storage_compatibility::project_layout_v8::` | 9 |
| `storage_compatibility::project_layout_v10::` | 2 |
| `project_import::` | 14 |

共 41 项。首次新测试装配存在无效 iterator 方法、缺少 DefinitionTurn session 与旧 v6 fixture 未剔除新 Action 字段；仅修正本轮测试生产者后重新编译，v12/v4 最后 8 项复跑通过。其余 33 项在同一生产源码、两处 fixture 调整前通过，未重复执行。真实测试包含已提交 10→11 后 12 故障回滚、从 11 继续、二次回读，以及原 Evidence 回执/hash、Review/Candidate/Accept 依据和原命令恢复。

Host 使用独立测试 target，经 `application-build-context.ts --env test sequence` 执行同样形式的 `cargo test -p sdable-desktop --lib <filter> --no-default-features -- --nocapture`：

| filter | 通过数 |
| --- | ---: |
| `control_plane::change::evidence_admission::tests` | 2 |
| `commands::candidate_gate::tests` | 1 |
| `commands::capture_evidence::tests` | 5 |
| `commands::evidence_review` | 26 |
| `commands::agent_context` | 4 |
| `commands::change_history::tests` | 2 |
| `control_plane::change::commit_tests::evidence_action_and_history_rollback_together_without_pending_bridge` | 1 |
| `control_plane::change::ready_commit_tests` | 3 |

共 44 项，正常 Host lib test 编译通过。新领域 owner 检查合法摘要、非法摘要无 Action/Evidence/History 部分提交、同请求重试、摘要冲突、持久历史失败回滚和重开。首次编译因隔离树缺少既有构建资源停止；只复用已生成 notices/MCP/Registry 构建资源后执行成功，没有启动 Registry、Connector 或 App。Core/Host 所属格式和 diff 检查通过；没有运行 Catalog 或完整套件。

纳入 `690fc6126` 后，父上下文重新执行 Host 正常 lib test 编译（42.65s），并实际运行 `commands::capture_evidence::tests` 5 项和 `control_plane::change::evidence_admission::tests` 2 项，全部通过。命令仍为测试环境 `sequence` 与相同 Cargo 参数，使用已静止的 Host 子任务 target。该 7 项是前述 44 项的后继版本复验，不重复累计为不同场景数。Core 和前端源码没有因这笔 Preview 增量改变，未重复相同检查。

所有本次修改的行为源文件低于 900 个物理行，最多为 891 行；两个被修改的 locale 目录仍符合既有 2000 行声明式登记，未提高例外。当前 Binding admission/trust/reset、原文生成 summary 和旧 Review Dialog 的可达入口已删除；最终文本检索命中只包括受控历史类型、历史 DTO、`#[cfg(test)]` 旧图片转换夹具及 Human Capture 来源 owner 名称，后者不是当前资格字段。

### 合并态已执行检查与新基线问题

- 两个 Change 的严格 OpenSpec 再次通过；22 个 Requirement / 107 个唯一 Scenario 地址精确匹配，新实施记录链接可解析。
- 四个浏览器文件整组实际为 17 passed、4 failed。失败均位于 `evidence-review-entry.spec.ts`，trace 记录 `TypeError: Cannot convert undefined or null to object`；init 新 `ProjectEntry` 对 `acceptedResults` / `pendingAcceptCommands` 调用 `Object.values`，原夹具未提供这些新增集合。该 test 与 `ProjectEntry` 均未被本次实现修改，源码与 `68975b10d` 一致。其余 17 项包含摘要、完整原件、晚到拒绝、正式详情和真实滚动；随后四类材料 1 项、历史 2 项通过，共 20 个合并态浏览器用例通过，未把这 4 项算入。
- presentation contract 14 项再次通过。
- 合并态 TypeScript 检查失败于 `apps/desktop/src/lib/desktop.test.ts:121-122`：Accept 测试传入 `"request"`，当前参数从 `crypto.randomUUID()` 推导为 UUID 模板类型。该测试文件与新 init 完全一致；本次 `desktop.ts` 差量只有 Capture summary 入参，未改 Accept 函数。
- 合并态 source-size 检查失败于 `apps/desktop/host/src/lib.rs:650` 的既有 `include!` boundary fixture。该文件与 `68975b10d` 完全一致；未为通过门禁删除、移动该入口或放宽检查。此项不属于本次摘要契约修复范围，按附带问题原样记录。

用户明确选择“保留并记录这些基线失败，按本次差异 CR 继续合入”。因此保留两处测试适配问题及上述 source-size 基线失败，没有修改相关测试、断言、产品逻辑或检查门槛；不将这些结果改记为通过。原生 fixture 在合并后的 Core/Action 契约上再次离线编译成功（36.97s），仍未执行生产器或 App。

## 真实层待验前提

本轮只读检查确认测试配置 `config/environments/test.json` 指向 `http://127.0.0.1:4873/`；本机连接结果为 `ECONNREFUSED`。所检查的主 checkout 中没有 `.runtime/local-delivery/registry` 和 `connectors/codex/.runtime`，不能据此确认已有可用的测试交付材料。现有交付准备入口要求真实包、完整依赖、准确 integrity 和显式 Registry 认证，不能以直接拷贝连接器、伪造目录或替换 IPC 绕过。

用户已选择本轮保留真实 Agent/原生待验。后续需要先按既有本地交付契约准备 Registry 与声明的 Connector 材料，再运行真实 worker 提交、独立 reviewer 完整上报、摘要/详情与重开历史回读；原生 UI 与真实 Agent 结果分别记录。fixture、浏览器、Core/Host 单测及独立 CR 不替代这些证据。
