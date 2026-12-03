## RENAMED Requirements

- FROM: `### Requirement: 完善方案自动提交默认请求`
- TO: `### Requirement: 完善方案可提交调整方向`

## MODIFIED Requirements

### Requirement: 描述指向待完善的 OpenSpec
系统 SHALL 将唯一的方案入口放在描述下方、OpenSpec 上方。入口按钮及方向弹窗 SHALL 使用相同标题。Draft 尚未保存通过 OpenSpec 校验的 Definition 文档时 SHALL 显示「生成方案」；保存后 SHALL 显示「调整方案」，包括已保存文档失效并保留供阅读时。Draft 的标题 SHALL 由是否存在已保存的 Definition 文档决定；Running 已有冻结 Definition 或已保存文档时 SHALL 显示「调整方案」，否则保持「完善方案」。按钮、弹窗和预设消息 SHALL 使用同一动作标题。按钮 SHALL 仅显示文字。空 OpenSpec SHALL 灰显标题且不渲染文档标签；hover 与键盘 focus SHALL 强调 OpenSpec 标题，标题只短暂脉冲一次；减少动画设置 SHALL 禁用脉冲。入口 SHALL 保持既有聊天路由能力与确认边界，不声称点击即已生成，按钮下方 SHALL 不显示说明性文字，并与 OpenSpec 标题保持紧凑的 12px 间距。

#### Scenario: 空方案与已有方案
- **WHEN** 用户查看尚无已保存 Definition、已有当前 Definition 或保留了失效 Definition 的 Draft
- **THEN** 尚无文档时按钮与弹窗 SHALL 同称「生成方案」，OpenSpec 仅显示灰色标题；存在已保存文档时两者 SHALL 同称「调整方案」，文档仍可读且沿用适用性提示
- **AND** 所有状态下按钮 SHALL 仅显示文字，hover 与键盘 focus SHALL 强调 OpenSpec 标题；点击可用入口 SHALL 打开可填写调整方向的弹窗
- **AND** Agent 路由不可用时入口 SHALL 禁用，查看与点击 SHALL NOT 确认 Definition 或启动执行

### Requirement: 验收缺口去重且保持来源

系统 SHALL 在 R 所属“复核与证据”区域的“复核结论”小节默认展示当前正式结论 summary，在所选 E 内使用“证据摘要：”展示该 Evidence summary 与紧凑类型/来源标记。Evidence summary 属于材料提交者，不得标为复核摘要；代码与 R 的正式 summary 属于复核者。完整 R reason、Binding 适用理由、自身 limitations 及显式 evidenceFeedback.reason SHALL 归属各自对象并默认折叠；主要缺口必须保留在对应短文案。仅同一归属内完全相同文字可以去重，不能把R整体否定复制到全部E，也不能把一个E的限制挪成所有材料共有的结论。SHALL 删除重复的“需要补正”汇总区域；无当前材料时保留中性材料缺失事实。

每份当前材料 SHALL 保留当前 R 下的真实来源、适用说明和原件入口；历史 Human 事实通过已有记录保留。内部基础 ID 与技术提示不作为人读缺口；R 下 SHALL 删除“其他与历史材料”及“证明复核”区域，不另建同义数量入口或重复完整复核列表。代码摘要的“查看”、reviewer 既有正式结果入口及 Change 记录 SHALL 继续读取同一持久 Review。阅读层级不改变材料、结论或 Human 决策。

#### Scenario: 多材料共享限制与旧证据
- **WHEN** 两份当前材料有完全相同限制，另有不同限制和历史材料
- **THEN** 各 E SHALL 在自己的详情中保留自身限制，R 整体理由只在 R 详情呈现；同归属重复文字可去重，默认摘要保留关键限制；旧材料不进入当前列表或计数，只在已有记录保留
- **AND** 不利事实、完整要求原文、原始材料和仍有效的Human审阅操作 SHALL 保持可达，独立确认Evidence不再可达

#### Scenario: 方案与输入的对应提醒
- **WHEN** Core 接纳描述、基准分支或关联 Change 的真实变化并使先前 Definition 失效
- **THEN** 旧文档 SHALL 保留可读，Draft 入口 SHALL 继续显示「调整方案」，OpenSpec 标题旁显示中性 focus 图标，hover 和键盘聚焦 SHALL 说明方案与当前 Change 数据不对应并建议重新生成
- **AND** 提醒 SHALL 不自动执行生成或增加执行门禁

### Requirement: 完善方案可提交调整方向
系统 SHALL 将完善方案登记为共享 Agent 场景 `refinePlan`，按 agent-intent-configuration 已有登记使用 draft 意图与 Host 解析的已配置模型。确认提交 SHALL 复用首条讨论消息准入，默认请求 SHALL 要求读取当前 Change、关联上下文与 OpenSpec，完善目标、范围、约束、验收场景和验证方案，对阻塞信息提出问题，不自动确认 Definition、执行或 Accept。入口与消息 SHALL 复用 Sdable assist 按钮和讨论视觉。

入口 SHALL 继续遵守应用级准入、目标 Change 的适用条件和 Host 的 Agent 意图解析。完善请求的提交状态、重复触发限制和失败反馈 SHALL 绑定发起时的 Project、Change 与同一次请求身份；无关 Session 的活跃 Turn、后台事件或界面仍保留的聊天选择 SHALL NOT 额外禁用该入口。一次请求尚未结算或接纳结果未确认时，重复触发 SHALL 保留原请求身份并沿已有结算或核对路径处理，不创建第二次提交。其他符合条件的 Change SHALL 不因该局部请求被禁用。

#### Scenario: 点击自动开始完善
- **WHEN** Human 点击可用的完善方案入口
- **THEN** 弹窗 SHALL 提供可选的多行调整方向，打开或取消 SHALL 不创建讨论或发送消息
- **AND** Human 确认时，非空方向 SHALL 附加到本地化默认请求的正文，并随同一次首条 userMessage 发给该 Change 的 Agent；留空或仅有空白 SHALL 发送默认请求
- **AND** 提交 SHALL 使用 refinePlan 的 draft 意图配置及既有 sdable 来源和预设标题，不继承其他讨论的 Agent 或模型；普通 New Session SHALL 仍保持空白

#### Scenario: Running 使用已有方案语义

- **WHEN** Human 从 Running Change 发起方案讨论
- **THEN** 有冻结 Definition 或已保存文档时，入口、弹窗和提交的预设消息 SHALL 同称「调整方案」；缺少该依据时 SHALL 同称「完善方案」
- **AND** 首个已接纳的预设输入有非空 Human 方向时，Session 标题 SHALL 为动作标题、` | ` 与该方向的单行摘要；无方向时 SHALL 只用动作标题。标题沿用既有持久化和长度边界

#### Scenario: 准入失败后恢复
- **WHEN** 完善请求未被接纳
- **THEN** 系统 SHALL 显示既有发送错误并保留完整输入供 Human 修改重试，不自动重发
- **AND** 从同一草稿重试 SHALL 保留预设来源与动作标题；未编辑时保留原默认任务和 Human 方向的边界。编辑后仅把仍可证明未改动的默认任务归为 Sdable 内容；无法证明边界时将修改后的完整正文归为 Human 输入。Session 标题使用实际重试方向
- **AND** 已接纳后的执行失败或不确定结果 SHALL 沿用持久化 Turn 判定，不恢复为可重复提交的输入

#### Scenario: 运行中的其他讨论不禁用完善入口
- **WHEN** Human 先选择正在运行的独立讨论，再打开符合完善条件的 Draft Change A，且应用准入与 Agent 配置均可用
- **THEN** A 的完善方案入口 SHALL 保持可用，确认后 SHALL 在 A 的原定范围提交完善请求
- **AND** 切换到另一个空闲或运行中的无关 Session SHALL NOT 改变 A 的完善资格或模型选择

#### Scenario: 完善请求按目标去重且互不串扰
- **WHEN** Change A 的完善请求仍在提交或等待原请求结算，Human 重复触发 A，随后对符合条件的 Change B 发起完善
- **THEN** A SHALL 仅保留同一次请求，B SHALL 使用自己的 Project、Change、Draft 与请求身份正常提交
- **AND** A 的完成、拒绝或失败 SHALL 只更新 A 的请求和讨论；Human 已选择 B 时，A 的迟到结果 SHALL NOT 覆盖 B 的输入、错误或选择

#### Scenario: 真实拒绝与未知结果保持原恢复边界
- **WHEN** 完善请求被 Host 明确拒绝，或请求结果因连接中断而不能证明是否已接纳
- **THEN** 明确未接纳的请求 SHALL 保留原目标和完整输入，显示可修改重试的实际错误；未知结果 SHALL 保留原请求身份并沿已有事实核对路径处理
- **AND** 系统 SHALL NOT 将未知结果当作未发送而自动重发；应用关闭准入或 Agent 配置不可用时，入口仍 SHALL 遵守真实限制
