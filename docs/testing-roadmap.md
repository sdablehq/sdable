# 测试体系演进规划

状态：内部历史规划。以下阶段盘点保留 2026-09-04 的规划背景；截至 2026-09-27，仓库工作台、冻结 Runner、原子结果和并行调度已在 active Change 中实现。当前入口与限制见 [测试工作台](public/testing-workbench.md)，实际验证见 [verification](../openspec/changes/build-test-workbench/verification.md)。后文“尚未实施”仅指当时快照，不表示当前能力，也不代表本次已推广 Current。

本文件组织方向、依赖与交付顺序，不是第二份产品行为权威。Current 以
[`release-verification`](../openspec/specs/release-verification/spec.md) 为准；首期实现与验收记录见内部归档 Change
`establish-local-allure-reporting`（未随公开源码发布）。
M1 交付不代表整个测试平台已建成、Definition 已经 Human 确认或任何 Change 已被 Accept。

## 1. 讨论是否足够

足够确定总体架构、首期纵向闭环与各阶段验收；不足以一次性冻结长期平台的全部 Schema、界面与调度策略。
以下将用户已确定的方向、工程建议和延期决策分开。后续阶段进入施工前，再以独立 OpenSpec delta 固化其最小行为。

已确定的方向：

- 抛弃 ReportPortal；以开源 Allure Report 本地报告为起点，不使用 Allure TestOps。
- 被测系统是代码、运行系统和产物；Spec 是判断行为正确性的依据，而不是被测系统本身。
- 测试按支持能力、测试对象、测试执行组织；支持能力再区分执行与展示。
- 用例和 Plan 留在项目中受版本控制，不从 Allure 拉取，也不在报告里编辑权威用例。
- `fast` / `full` 是测试强度合约，不是执行器、并行策略或测试层级。
- Sdable 自身开发在 Commit 前执行并通过 `fast`，在 `request_ready` 路径再次执行并通过 `fast` 才能形成 Ready；发布前执行并通过 `full`。其他触发场景暂缓，不新增 Plan。
- 最终希望看到能力分类、用例与 Spec 关联、被测目标、运行过程、结果及能力演进。
- 长期可建立 `sdable-test`，复用 Sdable 的 UI、Preview 和治理对象；先建立可运行底座，不先造管理平台。
- Change 可以产出长期回归用例；历史 Human 判断可以帮助建立自动判定依据，但不能自动继承到新材料。
- 第一阶段建立完整、可独立支撑当前开发的 Allure 阶段模型，围绕当前 Spec/Requirements 构建用例，不以 Sdable 已能生产高质量 Change 为前提。
- 第二阶段在 Change 治理足够稳定、能够持续产生一定量有用的内部 Requirements 后启动；逐步将测试核心治理迁入 Sdable，接纳第一阶段用例并继续补充存量测试。
- 两阶段是治理承载方式的演进，不是两套测试事实；不为存量用例补造历史 Change、Definition 确认或 Human Accept。

## 2. 已有基础与明确缺口

以下是代码/文档盘点（报告行于 2026-09-04 更新）；具体执行证据见首期归档的 verification.md。

| 内容 | 已有入口 | 限制 |
| --- | --- | --- |
| Catalog / Plan | `quality/test-catalog.ts`、`test-plan-selection.mjs` | 有 Definition、layer、coverage、gates；不是原子用例全目录或资源调度器 |
| Spec 关联 | `quality/coverage.ts`、`catalog-preflight.mjs` | 有双向绑定与 basis 校验；绑定存在不等于测试足以证明整个 Scenario |
| 执行 / 本地 Run | `quality/run-test-plan.ts`、`run-store.mjs` | 顶层逐 Definition 串行；有摘要、事件、原始输出，不等于已具备完整崩溃恢复 |
| 报告 | `quality/reporters/allure-report.ts` | 已有 Allure 3.16.0 本地 HTML、重建和失败诊断；没有原子用例目录或 Sdable 产品入口 |
| 故障测试支点 | Reliability Kernel 的 design/tasks、既有 Host/Core 测试 | 固定 clock/ID、fake transport 等已被记录；不能把局部 fixture 视作通用 fake-agent 平台 |
| Preview / 原生测试 | Preview Runtime、`playwright.config.ts`、控制面矩阵 | Web、原生、真实 Provider 是不同证明层；尚非统一受控测试运行时 |
| 可视化能力目录 | 尚无统一入口 | Allure 的已有结果页不等于全部支持能力和未运行用例的目录 |

操作文档继续使用 [`testing.md`](testing.md)。本规划不覆盖另一任务中的 Goal/Ready Intent 施工，不复制其生命周期规则。

## 3. 最小模型与权威归属

| 维度 | 回答的问题 | 权威与复用边界 |
| --- | --- | --- |
| 支持能力 | 靠什么运行和展示？ | 执行工具/fixture 的现有实现；能力目录引用它们，不复制实现 |
| 测试对象 | 测谁、依据什么、在哪种场景？ | Git/产物拥有目标身份；OpenSpec 拥有行为；Catalog 关联两者 |
| 测试执行 | 选哪些、如何调度、实际发生什么？ | Catalog 派生 Plan，Runner 拥有调度、Run 与运行结果 |
| 展示 | 怎么看覆盖、步骤和失败？ | Allure 与未来 Sdable UI 只消费投影，不反写 Spec 或 Run outcome |

第一阶段由仓库内 Catalog/Plan、Runner 和本地 Run 承载测试核心，Human/OpenSpec/Git 与外部开发工具维持治理边界；Allure 只负责报告展示。
第二阶段将用例治理、计划发起、执行生命周期和证据关联逐项接入 Sdable；成熟底层执行器可继续复用，不能把“迁入”理解为重写所有工具或把状态所有权放到 UI。
未来接管涉及所有权变化的具体协议，必须在第二阶段 delta 中定义，不能提前把当前外部流程标为 Sdable-governed。

`Spec Scenario -> Coverage Binding -> Test Definition / Case -> Run Result -> Allure`
是一条可追溯链；支持能力和精确被测材料是执行的输入。

Test Definition 继续作为现有命令组身份。只有框架提供独立用例发现、执行结果或重跑能力时才增加 Case 粒度。
一个 Scenario 可由多个测试共同证明，一个跨领域用例也可以关联多个 Scenario；不能复制同一结果来虚增通过数。
未实现用例、未执行用例、执行失败、环境不可用必须可区分，不能因报告没有结果就显示通过。

### 元数据规划与字段说明

下表是语义约定和阶段入口，不是本次新增数据库 Schema。字段进入代码时必须有同义 comment，且由最近拥有者生产。

| 概念/字段 | comment：含义与生产者 | 缺失影响及阶段 |
| --- | --- | --- |
| Definition `id` / Case key | Catalog/框架的稳定身份，不随展示标题、Run ID 或文件搬迁自动改变 | 无法可靠追踪历史；既有 Definition 保留，Case 于 M2 引入 |
| `coverage` | 精确引用现有 capability、Requirement、Scenario，或工程策略；不拷贝 Spec 正文 | 无法证明行为映射；已有，M1 投影 |
| `targetModules` | Catalog 引用最近有明确职责的模块目录项，不靠绝对路径当身份 | 无法按被测模块统计；M2 引入 |
| `layer` | 证明层级，如 static-contract、unit、protocol、runtime、native | 无法区分静态检查与真实行为；已有，审查误标后投影 |
| `requiresCapabilities` | 由用例声明所需执行能力引用，环境 probe 产生本次可用性和原因 | 无法可靠 preflight/解释未运行；M2 最小引入 |
| `driver` | 确定性脚本或 Agent 操控等执行方式，不是通过判断器 | 不能识别操作的不确定性；M4 有消费者时加入 |
| oracle / oracle revision | 独立判断通过与否的规则及版本；不能仅用操控 Agent 的自述 | 无法证明自动通过；第一阶段随用例建立，M5 支持从 Change 提炼经审查基线 |
| Case parameters | 影响测试含义的输入维度；随机临时路径不参与稳定历史身份 | 无法区分参数化结果；M2 引入 |
| execution resources | 当前确需互斥/隔离的资源和占用范围，由执行能力暴露 | 无法安全并行；M3 引入，不预建通用锁平台 |
| Run basis | Git/产物、Spec/Coverage/Catalog/Plan digest；新增适用的 fixture/oracle/tool version | 无法说明证明针对什么；复用已有 Run basis，逐阶段扩展 |
| attempt / outcome / attachments | 本次执行事实及只读证据引用，由 Runner/框架生产 | 无法解释失败重跑；M1 使用已有粒度，M2/M3 细化 |
| source Change reference | 标识用例从哪个 Change 沉淀，不复制 Change 状态或形成用例权限 | 缺少来源追溯但仍可运行；M5 引入，存量用例不强制补填或伪造 |

模块分类先复用 Session、Change、Preview、Behaviour、Testing 等实际责任边界；这是候选目录，不是新产品实体。
每项有稳定 key、责任说明、owner 和源路径选择规则。路径只帮助定位，重命名路径不自动改变模块身份。
多模块测试使用多个引用；分类变更经显式审查。新增字段必须用于筛选、preflight、调度或证明，否则延后。

## 4. 开源 Allure 的角色与成熟方案比较

Allure 的标准模式是结果采集、元数据补充、HTML 报告生成；可以本地生成并查看，不要求建立长期运行的服务。
我们采用这个边界，不以 Allure 为测试计划服务。[官方工作方式](https://allurereport.org/docs/how-it-works/)

| 方案 | 取舍 |
| --- | --- |
| 原 ReportPortal | M1 已删除；不保留兼容读取、双写或静默回退 |
| Allure Report 2 / 3 | 同属开源报告方案；建议先验证 3，若存在实际适配阻碍再记录理由选择 2；最终只锁定一条运行路径 |
| Allure TestOps | 不在范围内；不将用例、Plan 或权限移交给外部平台 |
| 立即自建完整 sdable-test | 暂缓；先证明结果协议、用例分类与实际运行闭环，再复用 UI |

Allure 3 的分组与 history 配置不同于 2，不能混用两代命令或存储约定。
首期锁定确切版本和兼容结果样例后再形成操作文档。[官方迁移说明](https://allurereport.org/docs/v3/migrate/)

M1 已从现有 Definition/step 形成结果投影，明确标识粒度；不得将一个 Rust 命令组冒充其中所有原子测试。
M2 再评估官方 Node、Playwright、Rust 等适配器；能直接复用就不自写协议，缺口只补最薄映射。
Allure 的 result 文件包含独立运行身份、状态、步骤、参数和附件等字段；投影必须保留其语义，不把标题当 ID。
[官方结果格式](https://allurereport.org/docs/how-it-works-test-result-file/)

本地 Run 是唯一结果权威；Allure results、HTML 和 history 是可重建投影，不要求共享 Sdable 生产数据库。
初期使用各 Run 独立目录；history 只用于趋势，不用于判断新 Candidate 是否通过。
history、分组和附件配置可复用 Allure 本身能力，但禁用不需要的云上传/TestOps 集成。
[官方配置说明](https://allurereport.org/docs/v3/configure/)

## 5. 两阶段交付与门禁

只有两个顶层阶段；M1-M6 是阶段内施工里程碑，替代旧 P1-P6 编号，不代表六个独立产品阶段。规划与盘点已落文档，M1 已实现；M2–M6 仍未完成。
不以日期、代码量或 Change 数量单独作为完成条件。各里程碑施工前独立更新 delta、实现、coverage 和验证；支持测试的 seam 随对应本体改动同批交付，不能等 UI 完成后再补。

### 第一阶段：Allure 阶段

目标是完整的当前开发测试闭环，不只是替换 Reporter；不依赖 Sdable 自托管、自动生成 Requirements 或 Change 派生用例。
“完整”指下列模型有真实执行、失败、恢复和验证路径，不指提前实现所有工具适配器、穷尽场景或全项目需求补录。

- 支持能力：按执行/展示分类，复用现有测试框架、fake transport/fake-agent、fixture、Preview 等实际能力；目录明确已实现、不可用与缺失项，不把规划当可用工具。
- 测试对象与用例：围绕 Current Spec/Requirement/Scenario 建立可发现、可复用的用例，关联稳定目标模块、初始条件、操作和独立预期；正在变更的行为显式关联 active delta，不伪装成 Current。
- 测试执行：仓库内版本化定义和 Plan，由 Runner 选择、调度、隔离、执行并保留失败/中断/重跑事实；`fast` / `full` 仍是强度合约。
- 结果展示：Allure 查看实际结果、步骤、关联与附件；目录/覆盖输出补足未运行用例、能力和缺口，不要求 Allure 提供不存在的管理能力，也不先造管理前端。
- 使用闭环：开发者或 Codex 可以独立启动、定位失败、修复后复跑和重建报告；无需先在 Sdable 中创建 Change。测试可使用现有 Preview，但不因此宣称整个流程已受 Sdable 治理。

| 里程碑 | 交付 / 当前状态 | 依赖与进入条件 | 可观察完成条件 |
| --- | --- | --- | --- |
| M1 本地报告闭环 | 已删除 ReportPortal；Allure 导出、生成/查看、离线重建和 A1–A9 验证已落地 | 首期提案确认、版本/适配试验通过 | 同一个 Run 可追踪到 steps、Spec、basis、日志；失败与报告故障不混淆；离线重新生成无需重跑 |
| M2 可发现的能力与用例目录 | 模块、支持能力、原子用例映射和未执行清单；待设计 | M1 闭环，已有真实目录消费者 | 从一个 Spec 找到用例和执行能力；从能力找到依赖用例；能看到缺口而非只看已跑结果 |
| M3 可靠的执行编排 | 资源互斥、有界并行、timeout/cancel/retry、Run 恢复及本项目 Commit/Ready/Release 验证触发接入；待设计 | M2 最小身份/依赖明确；有至少两项可隔离任务；Ready 门禁另立 delta | 独立测试可并行，共享资源被串行化；进程被杀保留不完整结果；重跑不覆盖首次失败；本项目 Ready 无当前材料的成功 fast 就不能成立 |
| M4 Preview 与 Agent 真实闭环 | 可复用 fixture、受控 Preview、用户路径、Agent 操控与独立 oracle；待设计 | 相关本体 seam 同批交付；使用受控测试数据 | 从 Draft 到 Ready、重启/恢复等真实路径可复现；Human Accept 保留显式人工边界 |

第一阶段验收：选取当前 Spec 下的代表性关键路径，从发现用例、检查环境、实际执行、注入失败/中断、定位原因到重跑产生新证据走通；报告能追溯 Spec 和精确材料，未覆盖和未运行项可见。用例实际证明强度须经审查，数量和链接齐全不等于行为已覆盖。
用例积累贯穿 M1-M4，不等待目录或调度全部完成。优先覆盖 Session 中断/恢复、Turn/Goal/Ready 时序、Workspace 隔离及生命周期高风险路径；不趁机改写它们的产品规则。
首个用户价值门槛是 M1；M1-M4 是主线依赖，不阻塞当前本体修复，M4 所需 seam 随本体先行交付。

### 第二阶段：Sdable 阶段

启动条件不是抽象的“Change 完美”，也不机械约定若干条 Requirements，而是一次明确的阶段评审：

1. 第一阶段已能持续辅助开发，已有可重跑用例与真实失败证据，不依赖 Sdable 接管才能运行。
2. Sdable 的 Change 链路在实际使用中足够稳定，可以持续产出有清楚语义、场景和观察证据的内部 Requirements；不要求补齐所有历史需求。
3. 已积累一批可审查的真实 Change/Requirements，能选出代表性样本，提炼可重建前置条件、用户路径和独立判定规则；缺失的 Human 决策不能由 Agent 或测试补造。

满足条件后先建设最小接管闭环，再扩展产品入口；不一次性冻结 sdable-test 全部 Schema。

| 里程碑 | 交付 / 当前状态 | 依赖与进入条件 | 可观察完成条件 |
| --- | --- | --- | --- |
| M5 核心接管与 Change 沉淀 | 接纳已有用例，明确 Catalog/Plan/Run 的治理归属；新增 Change 来源关联、可重放场景及经审核 oracle；待设计 | 第二阶段启动评审通过，已选择存量与 Change 派生两类样本 | 两类用例进入同一执行/结果合约；在新材料上产出新证据；规则变化使不适用基线失效；不能自动 Accept Change |
| M6 sdable-test 产品入口 | 同一 UI 体系中的能力/用例/Run 视图与受控启动，复用成熟 Preview 能力；待产品设计 | M5 接管路径已有真实消费者 | 页面投影权威事实，离开页面执行仍可追踪；没有第二份用例和运行状态，存量测试可继续使用 |

第二阶段接纳与迁移约束：

- 接纳第一阶段的用例定义、稳定身份、Spec 关联和已有执行方式，不要求重写为 Change 派生用例；历史 Run 作为只读事实，不改写为新的通过证据。
- 存量人工整理用例与新 Change 派生用例是两种来源，进入同一目录和执行合约；避免重复统计同一场景/结果，同时允许多个用例共同证明一个 Scenario。
- 按能力逐项接管，明确每项唯一写入者和所有权切换点。Sdable 接管的旧控制入口应移除或明确失效；复用的 Runner 是受控执行后端，不得成为第二治理源。具体切换协议另立 delta。
- Allure 可以继续作为结果展示出口，迁移测试核心不等于必须废弃成熟报告工具；也不从 HTML 反向恢复权威用例。具体展示取舍在 M6 决策。
- 继续补充历史行为约束与测试缺口，并让新 Change 持续增加回归资产；不把“接管完成”误当“历史覆盖全部完成”。

### 存量 Requirements 与用例补齐（贯穿两个阶段）

已有 Current Spec 的能力直接建立关联测试；经确认但尚未表达的目标行为先进入 active delta，并经正常治理收口，不要求伪造早期 Change。
只有代码现状、尚未确认是否合理的行为，可以先记录观察和待确认缺口；这些现状记录不是产品正确性依据，不得冒充 Requirement 满足证明。
现有 Catalog 要求每项 Definition 绑定 Scenario 或明确工程策略：不能把未确认的产品行为冒充工程策略，也不能绕过 preflight。正式纳入前先补齐适用 delta/coverage；若需要独立的现状测试分类，另立 delta 后实现。
补齐按触及路径、风险和实际缺陷增量推进，不把全仓历史需求补录设为第一阶段的前置门禁。

### 已确认的验证触发与失败处理

2026-09-03 经 Human 明确决定，移除 4 个不适当的源码快照测试：局部编辑出口调用方快照、按钮 purpose/theme 综合源码快照、固定图标导入数量及供应商扫描、逐文件原生按钮数量清单。不修改对应产品约束，不新增替代机制；这些用例原有的其他检查也随用例移除，暂时失去的检查范围列入 Allure 阶段用例盘点。其余共享组件与 Header 测试保留；后续 `fast` 通过仅表示保留测试通过，不表示这些约束已获等价覆盖。

同次收束依 Human 授权删除语义不成立的全仓 catch/cause 扫描：该扫描将嵌套作用域的新错误强制归因于外层 catch，且不能区分包装与恢复阶段产生的新失败；正确的内层 cause 也会误报。保留已知包装边界、嵌套 cause 展示、脱敏与循环保护测试；不把移除扫描解释为取消错误诊断要求或已完成全仓错误链验证。

以下是本项目自身开发的测试策略，不把 `fast` 命令强加给 Sdable 管理的所有外部项目，也不改变通用 Candidate Gate 的适用性规则。

| 触发时点 | 必须执行 | 通过条件与拒绝行为 |
| --- | --- | --- |
| Commit 前 | `fast` | 本次待提交材料的检查通过才提交；失败不得绕过，修复后重新执行 |
| `request_ready` 路径 | 再次执行 `fast` | Commit 前的成功不能代替 Ready 检查；只有绑定实际 Ready Candidate 材料和当前测试定义的成功结果，才能参与 Ready 形成 |
| 发布前 | `full` | 完整发布边界通过才发布；失败、未完成和缺失环境不能伪装通过；其他 full 触发器以后再设计 |

Ready 检查属于第一阶段的测试接入，不等待第二阶段完整的 sdable-test 基建。它复用外部 Runner 的权威结果，Allure 报告成功不等于测试成功。
`request_ready` 请求被接纳与 Ready 已成立必须区分：若执行链路采用 Ready Intent/Turn 收束，测试检查必须与最终结算的材料绑定，不能因调用请求时已通过而忽略后续材料变化。具体启动时机、取消和结算协议复用届时的 Ready 权威合约，不在路线图中另建状态机。
检查失败、取消、执行异常或缺少可验证结果时均不得形成 Ready；验证后代码、测试、Spec 或适用配置变化时，旧结果不能证明新 Candidate，必须重新验证。

失败后先按权威 Spec/Requirement 区分：实现偏离则修实现；合法行为变更已使测试预期过期，则同步更新用例及 coverage 后重跑。不得通过删除有效用例、skip、放宽断言或单纯刷新 basis 来获得绿色结果。预期存在歧义时请求 Human 澄清，而不是修改 Spec 迎合当前代码；环境故障则先恢复环境，不假称产品 bug 或测试过期。

当前尚未自动实施 Ready 的 fast 门禁。接入前需建立关联 `release-verification` 与 `ready-acceptance` 的独立 delta，并对齐已有 active Change，覆盖成功、失败留在 Running、修复重试、材料变化和中断/取消；不得将此行为悄然加入 M1 Reporter 替换或直接推广 Current。
本次规则确认不新增定时、每次文件保存、目标分支更新等触发器；也不引入新的测试强度分类。

### M1 的完整验收走法

1. 选一个 deterministic Definition，执行实际命令并保存一个独立 Run。
2. 生成 Allure 报告，看到该 Definition 的真实粒度、Spec/策略关联、步骤和原始输出。
3. 注入一个明确失败，证明本地 Run 和报告均显示失败，不因报告生成成功而变绿。
4. 中断/破坏报告生成，证明本地证据保留且明确显示展示限制；不打开上次成功报告冒充本次。
5. 对已结束 Run 离线重建报告，不重跑测试，不改 Run outcome，不产生第二份测试执行。
6. 执行 `full` 或记录其未满足的真实环境门禁；缺少凭据/原生环境不能写成全绿。
7. 审查 ReportPortal 可达入口、配置、Reporter 专用测试均移除；历史文档保留为历史而非活跃配置。

## 6. 正交场景与执行策略

| 维度 | 候选取值 / 使用边界 |
| --- | --- |
| 被测责任 | Session / Change / Preview / Behaviour / Testing |
| 证明层 | static-contract / unit / protocol / runtime / browser / native / live-provider |
| 路径与终点 | 成功 / 拒绝 / 中断 / 恢复 / 超时 / 真正 Human blocker |
| 故障边界 | dispatch 前后、checkpoint、Provider response、settlement、Goal reconciliation、Accept effect |
| 并发 | 单执行 / 重复请求 / 同资源竞争 / 不同资源独立执行 |
| 环境与驱动 | fake / 真实 Provider；脚本 / Agent；Web / Tauri 原生 |
| 材料基础 | 同 HEAD / dirty / destination 推进 / 旧 Evidence / 配置改变 |

这些是场景选择维度，不是所有组合都适用。先声明适用性，覆盖高风险组合，再以 pairwise 等方法补盲区；不声称 pairwise 等于穷尽证明。
最小强制序列包括：重复提交；dispatch 后响应丢失；checkpoint 后重启；Turn 已持久化但 Goal 未结算；Ready Intent 后修改；Stop/terminal 两种竞态；目标分支推进；Accept 部分失败；Reporter 故障。
预期结果引用各自 Current/active delta，不在测试矩阵中重新发明状态机。

并行控制属于 Runner，不属于 Allure 或 Plan 名称。M1 保留顶层串行；M3 才加入依赖与资源 admission。
可隔离目录的单元测试可以并行；共享 worktree、app-data、原生前台窗口等需互斥或独立 fixture。
必须统筹子框架自身 worker 数量，避免“外层并行 × 内层并行”超额占用资源。

## 7. Preview、受控 Agent 与证据复用

测试应记录用户路径说明：从哪个入口、使用何种初始数据、允许哪些动作、期望看到什么、失败后如何回收。
它不是脆弱坐标脚本；选择器、端口、PID 和窗口标题是本次运行投影，不能充当长期目标身份。
Tauri 的功能验证走匹配的原生 Preview 能力；Web 检查不能替代原生证据。`(attemptId, serviceId)` 等身份由现有 Runtime 派生。
fixture 安装/恢复必须作用于明确测试目录和测试实例，不能覆盖用户真实 app-data；跨版本 Host 主动治理仍是独立议题。

Agent 可以操控和解释，不能单独用自己的“通过”声明完成 oracle。断言、Host 观察、受审核视觉比较规则必须独立于操控过程。
视觉类用例在自动判定尚未可靠前保留 Human review，不能通过放宽阈值伪造自动化。

历史 Human 接纳的是某次具体观察。沉淀自动回归时，需显式提炼输入、适用范围、期望、容差和 oracle revision。
以后相同场景仍须在本次材料上重跑；生成本次新 Evidence。Spec/oracle/fixture 不适用时请求重新审查。
接受测试基线、某 Requirement 的满足证明、Change 的最终 Human Accept 是不同事实；报告绿色不能替代其中任何授权。

## 8. 当前不扩大的范围与决策时点

| 决策 | 当前建议 / 何时确认 |
| --- | --- |
| Allure 确切版本及适配器 | M1 已锁定 Allure 3.16.0，使用 Awesome 单文件报告；原子用例适配器在 M2 评估 |
| 日志/附件大小与保留期 | M1 明确本地限制；不得静默截断或伪装完整；跨 Run 清理策略在实际规模出现后确定 |
| 未运行目录与能力演进 UI | M2 先目录输出；M6 再与 Human 确认 Sdable 页面，不承诺开源 Allure 已提供全部界面 |
| 资源锁范围和默认并发数 | M3 根据真实竞争场景确定；不预建跨 Host 分布式调度 |
| 哪类 Human 观察可自动比较 | M5 按具体场景确认，不能一概授权“相同截图即通过” |
| 独立 sdable-test 应用还是子模块 | 长期倾向复用子模块；M6 产品设计时确认，不影响 M1 数据方向 |

M1 已有足够行为边界，不要求 Human 选择实现细节；如果技术试验会改变本地优先、无云依赖或权威归属，必须停下确认。
2026-09-04 用户已授权推进 M1 并交付实际 Allure 界面，包含删除旧 ReportPortal 实现、安装本地依赖和执行验证；这不授权上传测试数据、批量改变业务用例或自动 Accept 实际 Change。

## 9. 维护与交接

路线图只记录施工安排；具体行为以对应 delta 为准。各阶段建立 Change 时补上链接、实际依赖、覆盖清单和未验证项。
Current 推广后更新 `docs/testing.md` 与 `quality/README.md` 的操作指引，保留本规划的历史阶段状态。
旧讨论里的 Allure/TestOps/ReportPortal 候选比较不再作为待选方向；本规划已明确选择开源本地报告。
每次交付必须区分“文档已写”“测试已实现”“测试已运行”“真实环境通过”“Human 已确认/Accept”。
