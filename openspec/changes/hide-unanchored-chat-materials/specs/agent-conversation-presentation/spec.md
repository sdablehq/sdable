## MODIFIED Requirements

### Requirement: 会话底部保留整体状态与必要的未定位历史

底部 SHALL 只承载会话整体状态与当前控制。缺少可验证聊天位置的历史治理材料、交互请求与结果、创建结果 SHALL 不在聊天流中渲染，SHALL NOT 以折叠历史、计数或卡片补位。现有固定领域入口 SHALL 保留其原有材料及读取契约，且独立于历史加载与聊天锚点。普通委派 SHALL 从纵向操作列中的子会话入口访问。Reviewer 对话的选择与正式复核结果的读取分别遵循 [Change 工作空间](../change-workspace-presentation/spec.md) 和 [Agent 活动展示](../agent-activity-presentation/spec.md)，requester 聊天 SHALL NOT 为复核补充入口或摘要。

#### Scenario: 无唯一位置时阅读必要历史材料

- **WHEN** 交互请求或结果、创建结果或治理材料的位置未加载、缺失、有歧义，或 Agent 历史不可恢复
- **THEN** 聊天流 SHALL 不渲染对应附加材料或末尾替代入口；持久事实及所属固定领域入口 SHALL 保留

#### Scenario: 旧交互类型或载荷无法完整恢复

- **WHEN** 旧记录只保留交互原文、旧问答对或缺少原生权限语义
- **THEN** 在可验证原位置或已有独立领域入口读取时 SHALL 保留原文及已知来源并明确未知部分；缺少位置时 SHALL 不在聊天流补位
- **AND** 历史材料 SHALL NOT 升级为可提交的新交互

#### Scenario: 历史恢复与当前待处理事项保持可见

- **WHEN** 会话正在恢复、仅能继续但无法回放、读取失败，或存在当前失败、结果未知和待 Human 处理事项
- **THEN** 会话整体历史状态及适用的只读重试 SHALL 保持独立可见；有精确轮次或任务归属的失败和待处理事项 SHALL 位于所属入口的收起摘要中
- **AND** 当前有效审批、交互、停止与恢复操作 SHALL 继续沿现有入口和权限处理，不被历史折叠吞掉；普通历史失败 SHALL NOT 被推导为当前阻塞

#### Scenario: 位置恢复后移除底部副本

- **WHEN** 更早页面、重试或增量更新带来唯一可验证的位置
- **THEN** 同一事实 SHALL 在原位置展示一次；方案事实 SHALL 恢复紧凑版本锚点并保留固定入口，其他消息及 Human 回答顺序 SHALL 保持
- **AND** 迟到的其他 Session、旧快照或重复回执 SHALL NOT 串入当前会话或重写用户的有效展开选择

### Requirement: 恢复对话合并可定位治理事实且不重复绘制

界面 SHALL 复用 Host 验证的事件身份、已保存的 Part 锚点及持久交互到接续消息的精确关联，将可定位的回答放到其可证明的位置；正文顺序 SHALL 继续由 Provider 回放决定。独立治理记录 SHALL 仅保留当前正文尚未准确承载且具有业务读取价值的材料，Definition 及其关联确认和保存 SHALL 从固定方案入口读取，缺少可验证位置的材料 SHALL 不进入聊天流；纯协调回执的展示隐藏、必要诊断和可视化分流 SHALL 遵循[会话附加事实分流](../agent-conversation-presentation/spec.md)。加载与失败提示 SHALL 独立保持可见。该展示投影 SHALL NOT 成为身份或 Human 权限的第二权威。

#### Scenario: 问答在重新进入后回到原 Part
- **WHEN** Host 已核验同一 Session/Turn 的助手身份，已恢复事件与交互事实的 assistantEventId 相同，且 afterPartId 在该消息中唯一存在
- **THEN** 界面 SHALL 通过既有时间线拆分在原 Part 后显示该回答一次，保持问题配对、答案和前后正文顺序
- **AND** 回答 SHALL NOT 同时出现在独立治理区；后续流式更新、刷新或切换会话 SHALL 不重复或串入回答

#### Scenario: 正文准确承载 Definition 与确认
- **WHEN** 已验证工具锚点和治理记录指向同一候选插槽，或已验证用户事件承载同一 Human 确认
- **THEN** 界面 SHALL 在该位置呈现一次对应精确版本的紧凑方案或确认锚点，并抑制同一事实的治理副本
- **AND** 助手重复输出的 Review 文本 SHALL 不产生新的方案卡或确认入口；真实工具调用及失败 SHALL 保留为可展开详情，不重复铺开完整方案；身份或内容冲突 SHALL 不隐藏权威材料

#### Scenario: 更早页面或恢复失败保留治理可读性
- **WHEN** 原 Part 与接续消息的可验证位置均位于尚未加载的页面、未命中或有歧义，或 Provider 仅能 resume、读取失败
- **THEN** Definition 及其关联确认和保存 SHALL 在固定方案入口保持可读，其余未定位材料 SHALL 不在聊天流渲染，子任务使用紧凑相关子会话入口；纯协调封装不单独展示，其必要状态与诊断仍由所属对象承载。正文与已有回放顺序 SHALL 保留，不伪造位置或补写缺失内容
- **AND** 早页或重试成功带来可验证锚点后，同一事实 SHALL 只在原位置展示一次锚点或所属内容，固定方案入口 SHALL 保持；回放内容 SHALL NOT 产生新的确认入口或执行授权

### Requirement: 原位锚点只使用可验证的 Part 归属

聊天中的方案、修订、交互结果与创建结果 SHALL 仅在 Host 已验证对应 Provider Part 归属时，以紧凑锚点或原位内容呈现。没有可验证 Part 归属时，界面 SHALL NOT 在 Turn 末尾、消息末尾、聊天底部或任何推断位置生成替代锚点或等效聊天流入口；对应材料 SHALL 保留持久事实，并在已有聊天流之外的领域入口维持其读取契约。

界面 SHALL NOT 以 Provider 名称、工具名、调用顺序、时间、文本相似度或“原 Turn 已结束”作为位置依据。历史恢复后出现可验证归属时，同一事实 SHALL 只在原位置呈现一次。

#### Scenario: 有可验证 Part 归属时在原位呈现

- **WHEN** Host 为方案、修订、交互结果或创建结果提供了已验证的助手事件与 Part 身份
- **THEN** 界面 SHALL 只在该 Part 之后呈现一次紧凑锚点或对应结果
- **AND** 点击 SHALL 打开同一持久事实，不建立第二份材料

#### Scenario: 没有可验证归属时不补位

- **WHEN** 对应材料缺少可验证 Part 归属
- **THEN** 聊天流 SHALL NOT 显示该材料的锚点、替代卡或推断位置
- **AND** 已有聊天流之外的固定领域入口 SHALL 保持可读并明确位置未确认

#### Scenario: 归属后来恢复

- **WHEN** 更早页面、重试或历史读取带来同一材料可验证的 Part 归属
- **THEN** 界面 SHALL 在原位置呈现一次
- **AND** SHALL NOT 因恢复而改变材料内容、确认资格或 Human 权限

### Requirement: 总体会话呈现真实 Change 创建结果

Changes 总体 Session SHALL 展示持久成功创建回执对应的真实 Change，包含标题、介绍和打开 Change card 的动作。简单创建工具 SHALL 继续使用专属结果卡；完整方案确认命令的结果 SHALL 融入所属方案弹窗的保存结果区及紧凑锚点，SHALL NOT 另嵌一张创建卡。回执 MAY 来自简单创建工具或完整方案的 Host 确认命令，身份 SHALL 来自原操作且匹配来源 Project。具有唯一可验证来源位置时 SHALL 在该位置展示；位置不可用时 SHALL 不进入聊天流；完整方案结果 SHALL 从固定方案入口访问。当前 Change 投影可更新标题，回执在已验证位置的链接 SHALL 不依赖当前 Change 投影是否包含该条目。创建成功与完整方案保存成功 SHALL 分别按实际回执呈现，不从助手文字、参数或 UI 本地状态推断。相同 Change 的重复回执 SHALL 在对应业务展示面去重，不改变 Session 归属或 Human Accept。

#### Scenario: 创建成功后打开结果

- **WHEN** Project Session 的简单创建工具或完整方案 Host 命令已持久创建 Draft，回执 Project 与来源 Session 一致
- **THEN** 简单创建结果卡或完整方案的紧凑结果锚点 SHALL 在唯一可验证的工具调用或 Human 命令位置展示一次并可打开对应 Change；无唯一位置时 SHALL 不生成聊天卡，完整方案结果仍可从固定方案入口读取
- **AND** 创建后物化尚未完成或失败时 SHALL 同时展示实际保存状态，不把“已创建”表达为“完整方案已保存”

#### Scenario: 创建失败或缺少真实身份

- **WHEN** 创建没有成功回执、身份不匹配、结果不可验证，或只在助手文字中提到 Change
- **THEN** 系统 SHALL 不展示成功创建结果，并保留实际错误和恢复入口

### Requirement: 会话附加事实按内容价值与可验证关联分流

界面 SHALL 根据现有事实类型、来源身份和唯一可验证位置，将会话附加内容投影到所属流内对象、隐藏纯协调展示，或保留必要的独立历史入口。该分类 SHALL 由最近的领域展示模块共同使用；SHALL NOT 按标题、文本相似度、时间或治理序号猜测正文位置，也 SHALL NOT 新增持久分类、消息、结果或授权。隐藏仅影响展示，SHALL 保留原持久事实与既有读取能力。

#### Scenario: Definition 与确认回到原有业务位置

- **WHEN** 治理材料包含候选提交、Definition 提案或正式 Human 确认，且存在同一身份的实际工具锚点、草稿插槽或对应确认位置
- **THEN** 同一未确认方案 SHALL 保留唯一草稿插槽，完整正文统一由方案弹窗承载；真实生成与修订 SHALL 在各自可验证位置保留一次紧凑版本锚点，点击 SHALL 读取对应精确版本；确认 SHALL 关联其实际确认的精确版本，已确认历史 SHALL 不被较新草稿替换
- **AND** 缺少完整材料、身份冲突或位置尚未加载时 SHALL 在方案入口保留必要历史材料及具体不可用原因；回放文字、点击查看与展示去重 SHALL NOT 产生新的确认或执行权限

#### Scenario: 四类 Human 交互响应关联原请求

- **WHEN** 问题回答、表单响应、外部步骤响应或原生操作权限响应拥有唯一可验证的来源消息及 Part
- **THEN** 界面 SHALL 在原请求之后以对应语义展示一次，保留问题答案、提交字段、接受、拒绝、取消或实际原生选项
- **AND** 外部步骤响应 SHALL NOT 表示远端操作已完成，权限响应 SHALL NOT 表示 Provider 已执行；无法恢复的历史选项和授权范围 SHALL 明确保持未知

#### Scenario: 协调回执隐藏而业务状态保留

- **WHEN** Sdable 持有父子消息投递、停止请求或子 Turn 结果的协调记录
- **THEN** 界面 SHALL 隐藏仅用于传递、判重和一致性校验的独立回执、内部标识与摘要，不将原始 JSON 铺入治理区或制造额外聊天消息
- **AND** 记录中唯一可用的启动错误、结果未知或失败 SHALL 仍按精确身份投影到所属子任务；无原调用位置时进入可访问的相关子会话入口，不因隐藏封装而丢失诊断
- **AND** 停止请求 SHALL 只表达已请求停止，SHALL NOT 推断执行已经停止、完成或成功

#### Scenario: Agent 间实际消息保留来源和正文边界

- **WHEN** 当前 Host 缓存或 Agent 实际回放提供了父子间真实消息正文
- **THEN** 界面 SHALL 沿已有来源和身份展示该正文并避免重复；接收方的输入 SHALL 保持其父或子 Agent 来源
- **AND** 隐藏协调回执 SHALL NOT 连带隐藏必要业务正文，也 SHALL NOT 从摘要还原正文、复制子会话全文或将其冒称 Human 指令

#### Scenario: 创建 Change 结果关联真实创建调用

- **WHEN** 同一会话中完整的已接纳创建回执与唯一创建工具 Part 匹配
- **THEN** 已创建 Change 的结果入口 SHALL 位于该调用处，保留标题、介绍和打开 Change 的能力，不再在会话末尾追加同一结果卡
- **AND** 缺少回执、结果截断、跨 Project 或匹配歧义 SHALL NOT 从 Assistant 宣称、参数、标题或最后一条消息补造成功与位置；已有可证明的结果但位置不可用时 SHALL 不在聊天流补位

### Requirement: 聊天交互按实际业务来源选择阅读容器

聊天中的 Definition Revision、Human blocker 等专用业务交互 SHALL 使用相应独立业务视图。普通 Questions、Form 和 URL 及其历史 SHALL 以中性的交互内容呈现在对话阅读区，与 Composer 分离；SHALL NOT 仅因 deferred、原 Turn 结束或 source=sdable 获得品牌能力卡。真实来源位置可证明时 SHALL 在该位置呈现；来源 Turn 暂不可读或没有位置时 SHALL 不在聊天流展示历史交互；当前待处理操作 SHALL 由既有输入区或领域入口承载。Runtime SHALL 保留原阻塞外框及其可用宽度，不将 Composer 面板或其负 margin/max-width 延伸布局搬入详情。

#### Scenario: blocker 保留阅读区与详情位置

- **WHEN** 原请求结束转 blocker，或 Human 在 Chat/Runtime 间切换
- **THEN** 聊天 SHALL 按既有交互种类使用中性普通交互或专用业务视图，Runtime SHALL 使用原阻塞/说明/决策外框和可用宽度，原位阅读与 Runtime 详情 SHALL 不挂靠 Composer
- **AND** 缺少可验证位置时，仍可在输入区或既有领域入口处理当前请求；可重试的接续失败可从输入区重试，历史结果 SHALL 不补位

#### Scenario: 工具来源不决定业务外壳
- **WHEN** 通用问答、普通读取、委派或预览操作由 SDable MCP 提供
- **THEN** 普通活动和交互 SHALL 使用对应通用表面；调用来源 SHALL 在详情可查，不单独增加品牌图标、治理标题或说明段落
- **AND** 实际需要专用确认的业务 SHALL 继续在其专用入口呈现精确对象、关键影响及可操作结果，不因工具外观精简而退化为普通问答

### Requirement: 存量历史展示降级不阻塞当前发送

既有 Provider 历史中缺少受支持输入封装、唯一关联或精确位置时，系统 SHALL 按已知内容与顺序提供可读展示或明确的不可定位说明，不要求修复旧输出、补齐关联或完成全量历史对账后才允许当前输入发送。本规则只放宽存量输出的展示完整性与精确对齐保证；当前输入的 Session 身份、执行去重、权限、治理确认与结果未知语义 SHALL 保持原权威。

系统 SHALL NOT 猜测历史消息所属 Turn、伪造正文、将旧材料呈现为本次输出，或以展示降级改变 Definition、Accept 和 Evidence 事实。没有可证明位置的治理材料 SHALL 保留持久事实及已有聊天流之外的领域入口，并 SHALL 不在聊天流渲染，不新增历史迁移或后台修复流程。

#### Scenario: 旧输出不能精确关联

- **WHEN** 已有会话中某段旧输出缺少可验证关联，但当前 Session 仍可继续执行
- **THEN** 界面 SHALL 保留已知内容或明确其展示缺口，并允许当前输入沿正常发送路径继续
- **AND** SHALL 不以补齐旧位置或恢复完整历史作为准入前置条件，也不猜测关联

#### Scenario: 当前治理确认仍需精确材料

- **WHEN** 历史位置缺失但 Human 打开方案确认、权限请求或正式证据
- **THEN** 对应操作 SHALL 继续校验其原有精确身份与资格；缺失资格 SHALL 不因历史展示降级而获得授权

### Requirement: 治理材料位置由生产边界提供

Definition 材料、修订入口与持久交互结果 SHALL 消费同一生产边界提供的可验证来源关系。材料身份、版本与资格 SHALL 独立于聊天位置保持权威；位置缺失时 SHALL 保留聊天流之外已有的独立材料入口。UI SHALL 不通过解析展示工具结果、工具标题或正文寻找治理材料所属位置。

#### Scenario: 工具结果截断或包装变化
- **WHEN** 一次有效 Definition 提交已有独立材料与来源关联，而展示工具结果被截断、包装变化或尚未加载
- **THEN** 材料 SHALL 仍从原入口可读，已证明的来源位置 SHALL 不依赖展示结果解析而丢失
- **AND** 缺少关联 SHALL 不猜测位置、不产生底部副本，也不放宽精确版本、适用性或 Human 确认资格
