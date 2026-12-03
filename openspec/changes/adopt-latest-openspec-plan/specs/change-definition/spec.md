## MODIFIED Requirements

### Requirement: Change 区分 Description 与 OpenSpec

系统 SHALL 使用 title 与 description 表达 Change 身份和用户意图，使用可选的 OpenSpec 文档包表达具体方案。description MAY 是粗略愿景，SHALL NOT 被要求充当完整执行方案。OpenSpec 产物 SHALL 遵循随附默认 spec-driven 的实际规则，Design SHALL 可选；所有 Agent 写入和上下文 SHALL 使用 description，SHALL NOT 接受已移除的 story 或 contract 字段。执行冻结对象 SHALL 使用 FrozenDefinition 命名，保持既有 Human 确认和执行约束。

#### Scenario: 创建与读取 Change

- **WHEN** Human 或 Agent 创建、编辑、读取 Change
- **THEN** 系统 SHALL 仅使用 description 表达用户意图，简单创建 SHALL 无需 OpenSpec

#### Scenario: 为既有意图生成 OpenSpec

- **WHEN** Agent 为既有意图生成 OpenSpec，或通过专用修订入口提交文档
- **THEN** 普通方案生成 SHALL 保持当前用户意图，不一致 SHALL 拒绝写入；专用修订入口显式提供的新 Description SHALL 作为待确认内容展示，只有 Human 确认该精确提案后才可成为当前意图
- **AND** 专用修订省略 Description 时 SHALL 保持当前已确认值，SHALL NOT 通过生成文档、补入待处理编辑或普通聊天隐式改写 Description

#### Scenario: 旧协议被拒绝

- **WHEN** 调用方只提交 story 或 contract 而未提供 description，或在完整方案中混入旧字段
- **THEN** 系统 SHALL 明确拒绝，SHALL NOT 别名读取或默认为空意图

#### Scenario: 更换基准分支

- **WHEN** Human 确认更换 Draft 基准分支
- **THEN** description SHALL 保留，OpenSpec 文档 SHALL 保留但标记不再对应当前输入，该旧方案 SHALL 失去当前确认与交付资格，须基于新输入登记新的 latest
- **AND** 二次确认 SHALL 明确保留 Description、保留真实旧版本材料并提示生成与新输入对应的版本，旧版证据不计入新版

### Requirement: Definition 是可选且经明确确认的工作成果

系统 SHALL 将 Agent 生成、Human 明确确认并由 Host／Core 保存的 Definition 视为可选工作成果。新材料接纳时 SHALL 使用原生校验并固定完整结果；确认时 SHALL 绑定 latest 的精确版本，Requirement SHALL 从该方案同版完整结果 Spec 读取。Definition 缺失或验证失败 SHALL NOT 迫使系统伪造 Definition、Requirement、Spec impact 或无 Spec 影响声明，也 SHALL NOT 单独阻止非空 Draft 经 Human 明确批准后进入 Running。

#### Scenario: Host 保存经过确认的 Definition

- **WHEN** Human 确认完整 Review 且 Host 执行对应保存
- **THEN** 系统 SHALL 核对 latest 版本资格并记录该受控操作的精确确认与结果
- **AND** SHALL 消费该版本已接纳的完整 Spec 与验收清单

#### Scenario: Draft 没有 Definition

- **WHEN** Human 请求推进一个非空但没有 Definition 的 Draft
- **THEN** 系统 SHALL NOT 创建替代 Definition、零影响声明或虚构 Requirement
- **AND** SHALL 将当前 Revision 交给统一的 Approve & Run 二次确认

#### Scenario: 可选 Definition 验证失败

- **WHEN** 新材料被原生校验拒绝，或保存时版本已过期
- **THEN** 该操作 SHALL 失败且不得产生权威 Definition 或 Requirement
- **AND** Draft SHALL 保持可编辑，失败 SHALL NOT 被提升为独立生命周期状态

## ADDED Requirements

### Requirement: 原生 spec-driven 方案按完整结果接纳

系统 SHALL 接纳随附 OpenSpec 默认 spec-driven 的合法方案，产物与目录 SHALL 以原生 schema、项目规则和实际输出为准。Design 可选、嵌套 capability、ADDED/MODIFIED/REMOVED/RENAMED、组合 delta、skip_specs 和 retire_capabilities SHALL 通过原生工具解释与校验。Sdable SHALL 在隔离材料中取得该方案对应 capability 的完整结果 Spec，并通过 canonical Official JSON projection 读取其全部 Requirement 与 Scenario，作为同版展示和验收清单来源；SHALL NOT 从 Markdown 建立第二语义解析，SHALL NOT 将全项目无关 Spec 加入清单，也 SHALL NOT 另行推导变更范围或跨版本 Requirement 对应。

本合约 SHALL 替换固定四文档候选结构及从 delta 派生验收项的生产协议。用户意图与必要边界 SHALL 交给所属起草执行，SHALL NOT 为凑齐字段生成 Design 或虚构 Requirement。Spec 原文与元数据 SHALL 作为版本材料保留，业务投影 SHALL 只有完整结果这一套。Sdable SHALL NOT 注入独立的 Definition 写作 profile 来规定正文分工、完整文档包写法或额外内容自检；方案内容结构与写作要求 SHALL 由 OpenSpec 指令及项目配置提供。

#### Scenario: 可选产物与嵌套路径
- **WHEN** 原生工具接纳无 Design 且含嵌套 capability 的方案
- **THEN** Sdable SHALL 登记其实际材料和完整结果，界面及验收 SHALL 可读取同版内容
- **AND** 起草输入 SHALL 不包含 Sdable 专用 Definition 写作 profile，也不要求加载其语言文件

#### Scenario: 嵌套能力在 Definition 和归档中保持完整身份
- **WHEN** 父 capability 与子 capability 各有 Spec，且另一目录下存在同名子 capability，Definition 只修改其中一个子 capability
- **THEN** 发现、材料写入、恢复检查、校验和归档均以完整相对路径定位目标；父项与另一同名子项保持原文，原生校验明确拒绝且尚未归档时，修正保留的 Change 后可重试；已完成的归档可再次观察

#### Scenario: 原生 delta 形成完整结果
- **WHEN** 方案包含新增、修改、删除、重命名或重命名同时修改
- **THEN** OpenSpec SHALL 产生对应完整结果，Sdable SHALL 通过 canonical Official JSON projection 读取其中全部 Requirement 与 Scenario，不投影操作历史或跨版本对应

#### Scenario: 无 Spec 变更与能力退役
- **WHEN** 原生工具接纳 skip_specs 方案或经 retire_capabilities 完整退役能力
- **THEN** 无结果的范围 SHALL 具有空 Spec 验收清单，原生材料与退役结果 SHALL 可追溯，不生成替代验收项

### Requirement: latest 只发布完整且不可变的方案版本

每个方案 SHALL 复用所属身份与版本 owner，latest SHALL 唯一指向最新成功校验并持久登记的完整快照。新建和修订 SHALL 使用同一版本合约，部分意图输入 SHALL 在提交前形成完整结果。快照 SHALL 固定准备基线、实际产物、完整结果 Spec 和所属校验事实；SHALL 由 Git 保存材料，项目库原子登记版本和 latest。版本内条目 SHALL 可精确定位，不要求跨版本稳定身份。原请求重放 SHALL 返回原结果。

草稿编辑、生成失败与 Tasks 执行进度 SHALL NOT 自行发布新版。新版发布后，所有方案消费和新业务操作 SHALL 以该版为依据，旧版数据只保留原事实。此规则 SHALL 替换「未采纳修订不改变当前交付资格」及仅标题变化复用旧资格的规则；旧版外部效果结算 SHALL 遵循 ready-acceptance 的原回执边界。

#### Scenario: 新版成功与失败
- **WHEN** 当前已有 V1，V2 起草或提交失败，随后一次提交成功登记 V2
- **THEN** 失败期间 latest SHALL 仍为 V1；成功登记后正文和验收清单 SHALL 整体切换为 V2，不出现混合版本

#### Scenario: 同内容与进度更新
- **WHEN** 新请求登记与上一版有相同条目的 V2，或只更新尚未提交的草稿/任务进度
- **THEN** 前者 SHALL 形成独立 V2，后者 SHALL 保持 latest；同请求重放 SHALL 不额外产生版本

### Requirement: 整版确认和发布复用原生材料边界

Human SHALL 明确确认实际展示的 latest 版本，生成、登记和普通讨论 SHALL NOT 推断确认。已确认 V1 后发布 V2 SHALL 使 V1 的当前执行与交付资格失效，V2 SHALL 等待自身确认。新建、Draft、Running、Ready 的确认 SHALL 共用该版本规则及既有专用操作，SHALL NOT 通过字段差异恢复旧资格。

确认后的材料物化/集成 SHALL 使用 Git 快照与原生操作，复用已有写入所有权、预期引用及请求回执。系统 SHALL 删除旧逐文件内容回写、删除白名单与中间字节恢复的生产路径。Git 效果与数据库登记 SHALL 沿原请求恢复，不宣称跨存储原子事务；已提交效果 SHALL 读回核对，实际未提交失败 SHALL 保留已登记版本及诊断。起草过程中文件修改次序 SHALL NOT 成为确认或恢复输入。

#### Scenario: 阅读期间 latest 更新
- **WHEN** Human 读取 V1 后 V2 成为 latest，再提交 V1 确认
- **THEN** 系统 SHALL 拒绝旧确认并提供 V2 阅读入口，SHALL NOT 将其转为 V2 确认

#### Scenario: 快照发布中断和重放
- **WHEN** 原生材料发布或结果登记中断，或成功响应丢失后重试
- **THEN** 系统 SHALL 按原请求核对实际 Git 与数据库结果并续结，已完成效果不重复执行，不重演草稿文件编辑过程

### Requirement: 稳定方案仅在所属边界接受必要检查

已登记方案 SHALL 作为稳定输入供执行直接消费。新材料的结构与语义校验 SHALL 由 OpenSpec 在接纳边界完成；普通读取、任务执行和证据提交 SHALL NOT 重复验证整份 Spec。版本适用性 SHALL 在所属 owner 的原子生效边界判定，实际 Git 写入冲突、权限、IO、进程与持久化失败 SHALL 由原 owner 处理和传播。

系统 SHALL NOT 新建草稿逐文件观察、源码字节门禁、历史全量一致性扫描、重复身份推导或逐字段防御来代替稳定输入契约。已有版本、事务、写入排他或原生校验已保证的事实 SHALL NOT 在上层另设检查。原生新材料校验失败 SHALL 返回真实诊断，latest SHALL 保持原已登记值。

#### Scenario: 稳定版本被连续消费
- **WHEN** 同一已登记版本被多次读取、执行任务或提交证据
- **THEN** 系统 SHALL 复用版本与解析结果，在必要生效边界判断资格，不重跑 Spec 校验或扫描起草目录

#### Scenario: 新材料被原生工具拒绝
- **WHEN** 新候选未通过 OpenSpec 校验
- **THEN** 系统 SHALL 返回原生诊断并保留原 latest，修正后提交按同一接纳流程处理
