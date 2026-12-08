# change-definition/revisions Specification

## Purpose

规定已有 Change 的待处理意图、准备基础、修订提案和 Human 决定如何共同产生一份可追溯的交付版本。提案与当前内容各有独立身份，应用结果按原决定回读。

## Requirements

### Requirement: 修订工具按可选字段及已提交内容形成提案

Agent SHALL 通过同一 MCP 入口为 Draft、Running 或 Ready Change 提议标题、Description、完整 OpenSpec 中至少一项。标题与 Description 须非空。省略字段沿用已保存的 Draft 或已确认的 Running／Ready 内容。修订工具与提交校验 SHALL 由固定 schema 确定材料及文件观察范围，按既有固定材料校验文档；含 Spec 差量时对目标提交运行隔离试归档。工具说明 SHALL 标明可选字段、非空约束、省略语义、影响与 Human 确认边界。

#### Scenario: Agent 提交合法修订

- **WHEN** Agent 经同一修订入口提交基于实际准备基础的任一有效非空字段组合
- **THEN** 系统 SHALL 保存可审阅提案并等待 Human，当前标题、Description、文档和适用的 Draft／冻结 Definition 基础继续保持权威
- **AND** 仅标题、仅 Description、仅完整 OpenSpec 及它们的组合 SHALL 使用同一提议和确认流程

#### Scenario: 修订校验拒绝后再次提交

- **WHEN** 修订内容未通过字段校验、适用的 OpenSpec 校验或精确基础检查，Agent 随后修正并按当前允许基础再次提交
- **THEN** 原调用 SHALL 返回 isError=true 和可用 issues，不创建可确认修订或系统故障；后续有效调用 SHALL 正常登记并返回 isError=false
- **AND** 校验 runtime、材料读写或持久化异常 SHALL 保留原异常并旁路报告，不包装成内容校验不通过

#### Scenario: 省略字段不采纳待处理描述
- **WHEN** Agent 只提交完整 OpenSpec，且修订基于当前材料
- **THEN** 系统 SHALL 登记可供 Human 采纳的修订，展示文档差异；采纳后保留生效 Description。

#### Scenario: 空提交和非法字段不生成可确认提案

- **WHEN** 三项内容均未提供，或所提供的标题或 Description 为空白，或字段为 null、类型错误、文档包不完整
- **THEN** 系统 SHALL 返回对应字段的可操作校验问题，不登记可确认提案，也不修改当前内容
- **AND** 文档包中合法的空 specs 列表 SHALL 沿用既有零 Requirement 语义，不被误判为整份修订为空

#### Scenario: 提案与已保存待处理描述不同
- **WHEN** Human 已保存 B，Agent 基于新材料提出 C
- **THEN** 审阅 SHALL 显示拟议正文 C；B 持续生效直到 Human 采纳该精确版本。

#### Scenario: Draft 一次提出描述与完整方案修订
- **WHEN** Human 在 Draft 聊天请求调整目标及方案，Agent 通过与 Running／Ready 相同的修订工具提交新 Description 和完整 documents
- **THEN** 系统 SHALL 登记一份可审阅修订并展示修改前后内容，不要求 Human 先去详情页保存 Description，也不先改变当前 Draft
- **AND** 一次专用确认 SHALL 采纳整份精确提案，标题若同时提供 SHALL 一并应用；仅处理 SHALL 不开始实施

#### Scenario: Draft 首次补充文档和部分修订使用同一契约
- **WHEN** Draft 当前没有 OpenSpec，Agent 提交仅标题、仅描述或首次完整文档的有效修订
- **THEN** 系统 SHALL 使用同一提案与确认流程，省略文档时保留无文档事实，提供文档时校验并派生真实 Requirements
- **AND** 系统 SHALL 不要求先创建另一份方案实体、冻结 Definition 或执行工作区

#### Scenario: 修正差量的归属后提交修订

- **WHEN** Agent 将旧路径的差量改为当前所属能力的 MODIFIED Requirement 并再次提交
- **THEN** 系统 SHALL 归档结果通过完整 Spec 回读和适用的 Context 校验后登记本次修订，供 Human 审阅。

#### Scenario: 修订固定工作流的 Change

- **WHEN** 项目默认工作流已变，Agent 在绑定既有 Change 的会话准备修订
- **THEN** 修订工具 SHALL 按 Change 固定身份准备与校验；只有目标为 Project Plan 的编辑才比较 Plan 与当前项目工作流。

#### Scenario: 修订只访问固定工作流材料

- **WHEN** 官方 Change 修订 design 或外部 Change 修订声明的 review.md，工作区含无关且不可读的 Context 声明
- **THEN** Host SHALL 按固定 schema 选择读取对象并完成校验。

#### Scenario: 固定绑定读取错误

- **WHEN** 修订工具发布或提交时已有绑定读取失败
- **THEN** Host SHALL 返回绑定读取诊断并保留原依据。

### Requirement: 已建 Change 的修订只绑定准备时的实际基础

修订 SHALL 记录目标 Change 和准备时的 `Change.revision`，沿用原 Plan 版本及校验来源。登记时核对准备基础。材料升版后须重新准备，无需逐字段判断或合并。

#### Scenario: 并发修订或启动
- **WHEN** Draft 原样冻结进入 Running、另一 Session 登记独立 Plan，或仅 Git HEAD、运行状态变化
- **THEN** 原 Plan 若仍为自身当前版本、材料版本相同且阶段允许，SHALL 仍可精确采纳。目标替换或阶段不允许时拒绝并保留原因。
- **AND** 材料相同而同一 Plan 的新修订已替代原修订时，首次采纳只允许新修订；旧页提交原修订仍被拒绝。

#### Scenario: 历史材料
- **WHEN** 读取历史修订
- **THEN** 系统 SHALL 保留原内容、引用和可证明的准备与确认事实。旧未确认版本缺材料时须重新准备，原来省略的标题继续省略；已有确认的未完投影沿原决定恢复。

#### Scenario: 只变动无关材料
- **WHEN** 基于 r1 的提案等待期间，目标 Change 的生效材料前进到 r2，即使变化只涉及提案省略的字段
- **THEN** 旧页首次采纳 SHALL 在写入事务内被拒绝，保留 r2 和原提案。返回“目标材料已更新，请基于当前版本重新准备方案”。

### Requirement: 专用决定精确应用一份修订

只有 Human 明确采纳才能将所见精确提案应用到原 Change。后台 SHALL 复用既有 Plan 身份、版本、指纹及决定记录，统一返回资格和原因，并在首次采纳的写入事务内复核同一规则。已提交决定按原命令回读，冲突决定拒绝改写。

#### Scenario: 单次应用组合与省略字段

- **WHEN** Human 采纳当前展示的有效修订
- **THEN** Core SHALL 一次提交所提供的标题、Description 或完整文档及真实派生结果。省略的文档保留原文、原校验来源或真实缺失，省略描述时保留生效正文。Draft 保持 Draft；已冻结的方案有实际语义变化时产生新的固定版本，旧版本可追溯。

#### Scenario: 仅标题变化或原值重复

- **WHEN** 已接受修订中只有标题实际改变，或所给文档和描述等于原值
- **THEN** Core SHALL 对实际改变的标题推进一次材料版本；相同内容只记录决定。保留文档与受审基础，不产生未变文档的写入、冻结或待恢复操作；响应丢失后可回读原决定。

#### Scenario: 拒绝、忽略和未完成的决定

- **WHEN** Human 拒绝或忽略提案，或者确认写入失败或响应丢失
- **THEN** 拒绝 SHALL 保留原内容和拒绝事实，忽略保留原内容与未答事实。写入前失败保留可读提案和精确重试资格。
- **AND** 结果未知 SHALL 先核对原命令；决定已提交时回读已采用的内容和原结果，不重复应用。

### Requirement: Human 手工保存描述直接生效

Human 在 Draft 或 Running 的现有入口保存时，Change SHALL 按所见版本原子提交正文、材料版本和命令回执。

#### Scenario: Human 在执行期间保存编辑
- **WHEN** Running 正文为 A、材料为 r1，Human 将正文改为 B 并保存一次
- **THEN** 详情和重开的编辑框 SHALL 立即读到 B，材料为 r2，无需再采纳；Draft 既有入口具有相同保存语义，各自保持原阶段。

#### Scenario: 保存同值、失败或重放
- **WHEN** 保存相同正文、事务失败，或已成功的原命令在响应丢失后重试
- **THEN** 同值 SHALL 保持版本，失败 SHALL 保持原正文与版本且保留输入，原命令重试 SHALL 返回原回执而不再写入。

#### Scenario: 连续编辑发生版本冲突
- **WHEN** 编辑者开始输入后另一保存先推进材料版本
- **THEN** 首次提交旧基础 SHALL 被拒绝并保留输入，重读后可基于当前版本编辑。

#### Scenario: 聊天修订不要求先编辑描述
- **WHEN** Human 在聊天表达调整意向
- **THEN** Agent SHALL 能在允许修订的阶段基于当前材料直接提案；普通聊天和提案登记均保留生效正文，直到 Human 采纳精确版本。
