# agent-collaboration/context-materials Specification

## Purpose

规定绑定会话如何按精确材料身份读取有界内容。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Batch context reads share one scoped snapshot

Host SHALL 提供只读 sdable_read_context_batch，单次调用仅构建一个当前 Session 固定范围内的上下文快照。批量与单项读取 SHALL 共用材料身份、排序、版本和拒绝语义，不允许 Agent 指定另一个 Project、Session 或文件路径扩大范围。

#### Scenario: Read several exact materials together

- **WHEN** Agent 提交最多 16 个精确 ref/version 及可选材料 offset
- **THEN** Host SHALL 从同一快照按请求顺序返回各项内容、原请求位置和每项 nextOffset
- **AND** 一项缺失或版本过期 SHALL 仅返回该项错误，其他有效项仍可读取，SHALL NOT 自动替换过期版本
- **AND** 含错误项的 MCP 结果 SHALL 标记 isError，同时保留成功项，防止错误详情被成功输出预算丢弃

#### Scenario: Invalid batch and retry

- **WHEN** 请求为空、超过 16 项或包含非法参数
- **THEN** 系统 SHALL 拒绝请求且不改变领域状态
- **AND** 修正参数或刷新目录后 SHALL 可重新读取

### Requirement: Batch index and material responses are bounded and resumable

批量目录 SHALL 保留原目录顺序与版本，一次最多返回 200 项。文本 JSON SHALL 不超过 128 KiB；材料正文保持既有单项页长，超出整批预算时 SHALL 返回首个未处理请求位置 nextRequestIndex，SHALL NOT 跳过或声称已读取未处理项。单项元数据大于整个批量文本预算时 SHALL 明确拒绝，允许使用单项读取。后续目录页 SHALL 携带相同目录版本，目录变化 SHALL 拒绝混合分页。

#### Scenario: Large catalog needs fewer calls

- **WHEN** 同一快照有 120 个普通大小目录项
- **THEN** 批量目录 SHALL 一次返回全部条目，而原单项目录接口仍可按每页 40 项读取

#### Scenario: Response budget requires continuation

- **WHEN** 有效请求结果超过批量文本预算
- **THEN** 返回结果 SHALL 保持预算内并明确下一目录 offset 或材料 nextRequestIndex
- **AND** 继续读取 SHALL 无遗漏且不拆坏 Unicode 字符

#### Scenario: Catalog changes between pages

- **WHEN** Agent 用旧目录版本续读批量目录
- **THEN** 系统 SHALL 拒绝并要求从 offset 0 刷新目录

### Requirement: Batch image materials retain original attachments

Host SHALL 对批量中成功读取的图片材料首页返回原始图片附件并明确对应材料身份，不把原件编码放入文本内容。图片读取失败 SHALL 保留为该项错误，不丢弃其他结果；图片后续页 SHALL 不重复附件。附件不计入文本预算，附件数量 SHALL 不超过请求项上限。

#### Scenario: Mixed image and text material reads

- **WHEN** 批量请求包含图片首页、文本和一个不可读图片
- **THEN** 可读图片 SHALL 保留原件与材料关联，文本 SHALL 保留内容，不可读项 SHALL 明确失败

### Requirement: Agents discover batch reads without additional execution authority

有权的 Session SHALL 可从真实目录发现批量材料读取的精确输入，发现和读取不增加执行权限。

#### Scenario: Agent discovers and uses batch context

- **WHEN** Agent 为多材料任务读取工具目录及上下文指引
- **THEN** 系统 SHALL 通过实际目录与 MCP 输入契约取得同一批量入口，按授权范围请求索引或按精确引用与版本请求材料，沿用单项读取的范围限制。
- **AND** 目录续读在顶层提供 version 和 offset。批量材料仅接受 operation、requests 和可选 startIndex，材料的 version 和 offset 位于各请求项。catalogVersion 不是合法字段。

### Requirement: 工具记录的文本预算不存放重复图片编码

Host SHALL 在既有 Tool 文本裁剪前，将结构化图片附件和图片 data URI 投影为明确的图片省略标记，保留其他操作参数、结果元数据和既有截断标记。该投影 SHALL 不修改原图附件或 Evidence，也不将有界会话记录宣称为完整原始证明。

#### Scenario: 原生 Preview 返回大图片

- **WHEN** Preview MCP 返回结构化图片及操作元数据
- **THEN** Tool 记录 SHALL 保留观察版本、身份和可读元数据，图片编码 SHALL 不占用文本预算
- **AND** 原始返回值和图片附件 SHALL 保持不变

### Requirement: Agent 材料读取保持有界且目录变化显式

Host SHALL 优先列出当前相关材料，历史正文按需读取；目录 SHALL 带版本，后续分页 MUST 携带相同目录版本，变化时拒绝混合分页。Session 来源的 humanDecision SHALL 作为版本化材料按需读取，不在每次工具返回全量重复注入。普通工具文本总预算 SHALL 优先保留近期结果及结尾错误，原件附件不占用文本预算。

#### Scenario: 目录在分页期间变化

- **WHEN** Agent 使用旧目录版本读取下一页
- **THEN** Host SHALL 拒绝该分页并要求刷新目录，不能默默混合两个目录

#### Scenario: 有效决策与近期错误可读取

- **WHEN** 同一 Change 有有效 Human 决策和大段历史工具输出
- **THEN** 当前目录 SHALL 提供决策材料，工具文本投影 SHALL 保留近期结果和结尾错误，历史完整材料按需读取

### Requirement: Change Agent 从 changeRef 材料读取

协作域 SHALL 消费工作区 owner 返回的绑定目录、changeRef、材料身份与实际 HEAD，历史或源目录的可见性不得改变本轮执行位置。

#### Scenario: 当前 checkout 不匹配精确材料

- **WHEN** Change-bound Agent Turn 开始且 Project 当前 checkout branch 不等于 changeRef，或 HEAD 不等于 changeRef 解析出的精确 commit
- **THEN** 系统 SHALL 向 Agent 提供已绑定材料的 changeRef 与实际 HEAD，启动使用指定 cwd。

#### Scenario: 当前 checkout 包含 Human 改动

- **WHEN** 当前 checkout 等于 changeRef 且包含未提交内容
- **THEN** 系统 SHALL 区分源 checkout 的 dirty 观察与实际 Snapshot commit，派发使用已绑定的精确目录。

### Requirement: 会话绑定只读工具提供有界精确材料

系统 SHALL 通过现有 MCP 工具通道暴露只读上下文入口，Host 自动绑定 Session/Project/Subject。工具 SHALL 仅允许读取当前范围已列出的材料，不允许任意路径或数据库查询。

#### Scenario: Agent 分页读取原文

- **WHEN** Agent 提供材料引用、版本与分页位置
- **THEN** 工具 SHALL 返回准确正文、来源、版本和后续位置，并明确省略数量；Unicode 字符 SHALL 不被破坏

#### Scenario: 材料不可用或版本变化

- **WHEN** 引用不存在、超出范围或版本不匹配
- **THEN** 工具 SHALL 明确拒绝，不静默读取其他材料；Agent SHALL 能刷新目录并取得当前版本

#### Scenario: Agent 完成真实工具调用

- **WHEN** Agent 在受控 Session 读取默认上下文省略的材料
- **THEN** Agent SHALL 仅传引用与分页参数即可获得原文，且工具 SHALL 不产生领域写入

#### Scenario: 读取父子消息或子结果正文
- **WHEN** 已授权 Agent 通过 sdable_read_context 或 sdable_read_context_batch 首读、重读或分页读取可用的委派材料，或同批其他条目失败
- **THEN** 返回材料 SHALL 遵守同一范围与版本；读取任何条目均不改变目标 Turn、待投递状态、正文保留或续轮资格。跨 Session 越权仍被拒绝。正文按既有生命周期到期后明确其可用性。
