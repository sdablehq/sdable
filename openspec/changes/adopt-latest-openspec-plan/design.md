## Context

目标见 proposal.md。本模型的范围是**这份方案涉及的完整 Spec**：由 OpenSpec 在固定基线上应用该方案后得到的对应 capability 结果，包括其全部 Requirement/Scenario。未涉及的项目 Spec 不加入清单；同一 capability 内原本就存在的条款也属于本版验收范围。能力被完整退役时，其结果为空，原生退役事实保留在版本材料中。

已核对的原因与实现位置：

| 原因 | 当前实现 | 统一替换 |
| --- | --- | --- |
| 固定四类非空材料 | `command_support.rs::definition_documents_schema`、Core `DefinitionDocuments` 与 `validate_documents_shape` | 接纳 OpenSpec 实际产物与完整结果快照 |
| 只读部分 delta，跳过 RENAMED | Core `openspec/change_operations.rs`、Host `definition_validation` | 使用同一完整 Spec 解析投影 |
| 文件顺序进入确认/恢复 | Host `definition_documents/fixed_projection.rs`、`definition_projection_target` | Git 快照固定材料，复用既有 Git 发布和操作回执 |
| 对比与跨版证明延续 | 共享 DefinitionRevision 阅读、Requirement/Evidence 适用性 | 单版展示、单版验收，过期返回 latest |

## Decisions

### 版本生产与职责

讨论 Agent 传递用户意图、必要证据和边界。所属方案执行在隔离 worktree 中消费项目配置与 OpenSpec 指令，产物可选性、delta 应用、路径发现、元数据和归档由随附 OpenSpec 处理。禁止以 Sdable 的固定四字段结构缩减有效方案。

一次提交固定原生方案材料、准备基线、OpenSpec 生成的完整结果 Spec 和现有校验结果。Git 持久快照先成立，项目库再原子登记版本、结果引用与 latest；失败保留上一已登记版本，未登记 worktree 内容仍属过程数据。用已有方案/提案版本身份承载版本引用，Agent 从读取结果取得依据，Host 绑定所属执行可推导的身份。

读取、界面和验收复用 Core 的 `SemanticDocument / SemanticRequirement / SemanticScenario` 读取边界，优先由 OpenSpec 原生解析提供内容；删除另一路 delta 到验收项的业务投影。条目只需在版本内可定位，采用版本与文档/条目位置组成的引用即可；标题、排序和内容相似度不用于跨版本匹配。

### 生效与执行

latest 是最新已登记版本，confirmed version 是 Human 已确认版本，两者沿用原有确认事实。登记新版使旧版操作及交付资格失效，新版仍需 Human 明确确认。已运行操作在自身结果接纳或发布边界检查版本，过期结果不成为当前证据；已有实际外部效果按原回执结算，不伪造撤销。需要停止旧 writer 时复用现有停止与写入所有权。

草稿文件修改和 Tasks 执行勾选是过程事实，只有显式提交并成功登记才产生新的方案版本。相同请求重放返回原回执，不制造新版本。整版确认后使用 Git 物化/集成版本材料，复用已有 worktree、tree/commit、原生冲突检查、带预期旧值的引用更新及操作回执。Git 引用与 SQLite 不声称具有跨存储原子事务；沿原发布请求核对已完成效果并继续。

### 检查边界

默认已登记 Spec 稳定，执行直接消费其版本与解析结果。OpenSpec 校验放在新材料提交接纳边界；新基线或新的合并产物由所属原生流程处理。普通读取、每个任务、每次证据上报不重跑全量文档检查。

只保留有当前失败后果的检查：外部输入所属范围与原生校验、操作生效时的 latest/确认资格、真正写入时的 Git 冲突或预期引用、IO/进程/数据库实际失败及原请求幂等。复用最近 owner，避免层层重复。不得加入字段逐项自证、源码摘要、历史全量一致性、草稿目录扫描或文件改写顺序门禁。无需为任意外部篡改过程文件建立恢复模型。

### 新建与修订阅读

两种入口展示完整 latest，沿用同一阅读组件与各自确认操作。Tab 消费原生产物身份/相对路径，标题用于正文目录；可选 Design 缺省就省略 Design Tab。修订标记待确认版本，保留用户修订意见作为上下文，说明不充当第二份方案。删除前后对比、增删色、单双栏、比较基础读取及其确认门禁。页面更新保持仍适用的阅读位置，旧意见保持原版本归属。

## Replacement and integration

本 Change 的 delta 对下列旧约束作明确替换，其余来源、权限、独立执行及资源 owner 语义继续由原合约负责。实施时删除对应生产路径后接入新路径；推广 Current 时合并新规则并逐条清理旧句及旧 Scenario，禁止留下并行行为权威。

| Current / active Change | 本次替换的语义 |
| --- | --- |
| change-definition：修订工具按可选字段及已提交内容形成提案、Human 按精确提案版本确认定义修订、DefinitionRevision 通过唯一提案交互精确应用 | 部分输入先形成完整版本；删除字段差量应用、逐文件恢复，确认绑定 latest |
| change-definition：Definition Revision 使过时审查失效、未采纳修订不改变当前交付资格 | 新版成功登记即淘汰旧版资格；标题变化也不复用旧版证据，未提交编辑不改变 latest |
| change-definition：待确认方案依据明确事实保持适用、Definition 在单一精确提交上隔离准备 | 固定准备基线与发布版本，去除草稿文件逐项适用性门禁 |
| change-definition：创建方案时分配稳定身份并关联最新版本、两个候选登记 Requirement、完整方案确认由 Host 直接保存、Definition 保存进度覆盖真实工作与文档层级 | 复用方案身份、所属执行和原请求回执；内容由完整版本提供，进度只投影真实原生步骤 |
| agent-conversation-presentation：特殊交互面、Blocker、会话跨阶段读取自己的最新修订中的修订比较条款 | 均读取 latest 完整版本并绑定其操作；取消比较基础要求 |
| `compact-definition-revision-review` | 整体取代概览/变更双视图、逐行对比与相应待办，不继续实现旧设计 |
| `recover-definition-target-movement` | 复用新准备请求绑定新 Git 基线及同请求重放，生成结果进入新的完整版本 |
| `complete-definition-validation-metadata` | 新产物由 OpenSpec 原生 scaffold/metadata 流程生成，淘汰固定文档重建与补写逻辑 |
| `reclaim-owned-resources-without-material-gates`、`fix-definition-materials-on-project-close` | 保持原清理/关闭 owner，过程材料不变成新业务门禁 |
| ready-acceptance：Core 以当前 Attempt 的精确 Candidate 形成 Ready、Accept 只使用当前材料的既有适用性条件、基础变化在隔离材料上实际检查最终合并结果、明确验收只绑定本次适用的基础变化结果 | 对方案适用性统一按 latest；复用 Candidate、真实代码检查、Git 集成与明确 Accept |

## Risks / Trade-offs

- 版本每次登记后重新取得该版证据，重复条目与纯标题更新同样如此，这是明确选择的验收成本。
- 整版审阅减少差异定位能力；完整正文、目录和修订意见承担阅读支持。
- 空 Spec 或删除后的空结果不会产生伪造验收项；既有工程与 Candidate 交付条件仍要完成。
- 存量与日常写入均只保存每份方案 latest 的正文。历史事件和回执仅保存版本身份、决定及结果事实，不能藏有旧正文副本。存量 latest 的完整结果由原材料、原 Git 基线及 OpenSpec 原生转换产生；重建失败则整个维护步骤不提交，不回退旧条目，也不要求可恢复方案重新生成。既有升级备份保留于维护恢复边界，不进入新数据库的方案历史；不通过内容相似度转移旧证据或推断 Human 确认。

## Verification

见 coverage.md。重点执行无 Design、嵌套路径、四种 delta、混合 rename+modify、skip_specs、retire_capabilities；以及发布失败、响应丢失、旧版迟到、Human 确认与发布并发、重启和真实 Agent 新建/修订/验收。原生 OpenSpec、Git 证明工具语义，Sdable 测试只证明版本绑定、读取、确认与交付合约。
