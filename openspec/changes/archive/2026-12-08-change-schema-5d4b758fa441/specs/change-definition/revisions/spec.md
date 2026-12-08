## MODIFIED Requirements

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
