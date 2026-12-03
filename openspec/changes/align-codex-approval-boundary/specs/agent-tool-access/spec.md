## MODIFIED Requirements

### Requirement: 交互响应验证穷尽已知种类与决定

Host SHALL 对 InteractionPayload 及其各自响应种类穷尽匹配，新增成员 SHALL 要求显式定义响应验证，不得自动进入通用成功分支。Questions、Form、Url 以及 Elicitation 的 accept/decline/cancel SHALL 保持既有语义。原生 Permission SHALL 使用原请求约束的 selected optionId 或 cancelled，SHALL NOT 复用 Form/Url 的通用 accept 作为允许决定。历史旧 Permission SHALL 仅经所属版本转换和历史验证器读取，不作为实时兼容入口。

#### Scenario: 新交互种类不能继承默认接纳

- **WHEN** 开发者增加交互种类或回应决定而未补齐验证
- **THEN** Rust 编译 SHALL 拒绝非穷尽匹配
- **AND** 现有表单仅在 accept 时校验必填内容，其他无内容回应 SHALL 继续拒绝夹带表单内容；Permission SHALL 独立验证原请求选项

### Requirement: 通用用户输入工具向普通 Chat 提供选项交互

系统 SHALL 在所有普通 Chat 的 Session 工具集中提供 `sdable_request_user_input`，由 Agent 根据缺失信息、偏好或决策需要自行选择使用时机，SHALL NOT 限定在新增 Change、方案生成或预置业务场景。独立只读 Evidence Review SHALL 不获得该交互工具。工具 SHALL 接受 1–3 个问题，每题包含唯一 id、简短 header、question 和 2–3 个非空 label 选项；description 仅在选项名称不足以说明取舍时提供。UI SHALL 自动提供自定义回答。系统 SHALL 采用一套通用选项 输入区选择面板，简单/完整方案也使用该表单样式，SHALL 删除手动总结入口及场景专用消息解析或触发路径。

Host SessionController SHALL 从真实 Session 绑定稳定请求身份并持久保存后立即返回 interactionId，回答按问题 id 持久保存并在有效工具/消息边界投递；Agent SHALL 使用答案继续当前任务，SHALL NOT 要求 Human 再输入一遍。UI SHALL 只投影当前 Session 的 Host 请求，不以本地状态制造答案。用户提交前 SHALL 无默认答案，关闭和跳过 SHALL 不产生答案；工具 SHALL 不替代专用 Definition 确认、Human Accept 或执行权限。每个 Session SHALL 允许顺序或并发提出多个持久请求，不同 Session SHALL 相互隔离；普通异步 Modal SHALL 由来源 Session 的持久记录决定有效期，原 Turn 仅提供来源关联。

#### Scenario: Agent 在不同讨论场景发起选择

- **WHEN** Agent 在 Changes、Specs、Principles、Guide 或 Settings 普通 Chat 需要选项输入
- **THEN** 同一个工具 SHALL 接受合法问题，当前 Session 的 输入区选择面板 SHALL 展示选项与自定义回答
- **AND** 工具 SHALL 不要求 plan 类型、业务场景、Session ID 或 Turn ID 等可派生参数

#### Scenario: 自定义回答在选项列表原地输入

- **WHEN** Human 在通用选项面板中选择自定义回答
- **THEN** 该选项 SHALL 直接提供可聚焦的文字输入，无需先选择再转到下方输入框；聚焦或输入 SHALL 将当前题切换为自定义回答
- **AND** 切回预置选项 SHALL 返回该选项的 label，未提交的自定义草稿 SHALL 保留供再次编辑；空白自定义回答 SHALL 不可提交

#### Scenario: 简明选项不强制附属说明

- **WHEN** Agent 提供只有 label 的选项
- **THEN** 工具 SHALL 接受该请求，UI SHALL 只展示选项名称且不预留说明行
- **AND** Agent 提供非空 description 时 UI SHALL 展示该说明；两种选项 SHALL 使用相同的选择、回答和取消语义

#### Scenario: 回答后在同一工具调用继续

仅保留既有 Scenario 地址；回答按下述有效边界接收，不要求原 tool call 保持等待。

- **WHEN** Human 选择每题一个选项或自定义答案并提交
- **THEN** Host SHALL 先保存问题与答案为普通讨论历史，再在真实有效工具或消息边界投递按 question id 组织的答案并保留真实投递事实，不推断 Agent 消费
- **AND** 普通异步回答 SHALL 通过来源 Session 的统一消息输入发送：有可接收的当前 Turn 时 steering，否则进入统一队列启动后续 Turn；SHALL 不复活原 Turn、不附带 Composer 草稿或赋予治理授权；专用业务 blocker 仍沿所属接续准入

#### Scenario: 取消与停止

- **WHEN** Human 取消 输入区选择面板 或按 Escape
- **THEN** 系统 SHALL 仅收起普通异步问题并允许重新打开，不提交未答结果或默认答案
- **AND** Stop、断开导致 Turn 结算或 Turn 正常结束 SHALL 保留未答普通异步 Modal；原生权限 SHALL 随原执行过期，SHALL 不因无人回答而自动选择

#### Scenario: 无效回答与失败恢复

- **WHEN** 回答缺失、属于另一 Session、含未知 question id 或持久化失败
- **THEN** Host SHALL 拒绝且不返回成功答案；仍有效的请求 SHALL 保留，UI SHALL 保留选择及错误供重试
- **AND** 相同身份相同答案重试 SHALL 返回既有结果且不重复发送，不同冲突答案 SHALL 拒绝

#### Scenario: Session 切换与界面恢复

- **WHEN** Human 切换 Session 或重载界面
- **THEN** UI SHALL 从 Host 重新读取该 Session 的待回答请求，不串用其他 Session 的问题或异步回调
- **AND** Host 重启后既有 Turn SHALL 沿既有中断恢复处理，已接纳答案 SHALL 可回读，未答持久问题 SHALL 可重新回答，已过期原生等待 SHALL 不恢复；SHALL 不恢复已消失的工具等待或推断答案
