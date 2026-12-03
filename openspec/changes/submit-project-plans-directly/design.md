## Context

当前 Project Session 的 create/edit 接收起草请求并派生独立执行；候选版本与 Session anchor/Turn 准备身份绑定。Project 停止经 `wait_for_project_agent_turns_with_recovery` 调用方案恢复；`require_plan_executions_settled_at` 拒绝任何未结算的旧执行。这解释了已验证候选旁仍有 90806 且执行停在 closing 时，旧路径可以挡住 Project 停止。退出实例与根进程状态仍需原生复现核对。

## Decisions

1. 一次调用提交完整内容。在 Host 验证项目授权、目标、现有材料规则和 OpenSpec 后，由 Project 库在一个事务写入版本、当前版本指针及幂等回执；成功登记时同时记录本次写入 Session 的展示关系。验证期间的工作区只是调用使用的临时资源。无效输入、取消且未提交、进程中断或事务失败均无可读半稿；edit 保留前一版本。
2. 将请求重放与方案版本放在可跨 Session 核对的 Project 边界。响应丢失重放原回执；同一请求身份携带不同操作、目标或内容须拒绝。沿用现有请求身份传递能力，无法跨调用保持原身份时再定义最小稳定键。edit 不要求旧版本。使用既有事务串行写入，不新增编辑锁、协同或调度流程。
3. 展示关联是独立二元关系，关联身份在所属项目内唯一。Session 可显示多份方案，方案可以向多个 Session 展示。每次成功写入都关联来源 Session，保留其他写入者的展示入口。关联不是读写授权，跨项目依旧拒绝。既有会话事件和诊断可以作为历史来源，不参与权限、版本或正常写入。
4. 停止接纳与关闭遵循 Project 原 owner 的准入边界。等待实际在进行的有限校验/提交以及已拥有的资源释放；未通过、未确认或无运行资源的记录不进入关闭等待集合。已确认的保存责任依然按原命令结算。
5. 正式首发直接建当前 Project 布局，开发期来源不导入。
6. 保存按 commandId 幂等，每个新确认绑定一个精确版本。已有保存的方案仍可追加版本；首个确认已接纳的版本只能继续原命令，旧版本的结果不会被新版本覆盖。

## 方案与会话上下文

方案的业务输入是显式提交的完整内容及 Host 绑定的精确 Project 材料。持久版本、内容校验、读取、确认、保存均不解析或装配任何 Session 的正文、历史、模型、许可快照或 Turn 状态。Agent 可在当前对话中理解用户意图，然后显式提交完整作品；Host 不从对话补齐缺失材料。

关联表仅决定当前 Session 右侧显示的方案。新增来源展示记录不会导入原会话、注入方案正文、改写 Agent 的默认 Session 上下文或改变方案的分页版本。需要方案内容时，Agent 通过明确 planId 查询；Host 从已经认证的调用确定 Project，将该读取路由到 Project 方案 owner，并只返回有关该方案的持久内容、材料与版本。读取的版本、缓存键和分页令牌不包含 Session／Turn 或最新聊天锚点。继续使用现有 Session 认证和消息协议传输请求，各自的权限边界保持原义。

## Related Changes

- `session-owned-definition-view` 的项目完整方案集合以展示关联为准；既有 Change 修订继续沿来源会话展示。
- `adopt-latest-openspec-plan` 的生成者与独立执行前提须改为当前 Agent 提交。原生材料与 latest 格式工作按独立范围交付。
- `fix-definition-materials-on-project-close` 和 `reclaim-owned-resources-without-material-gates` 保持实际资源 owner/代次约束；本 Change 去掉未完成业务行对关闭的门禁，复用关闭与恢复入口。

## Delta reconciliation

实施前完成剩余条款的整段替换。重点是 `change-definition` 中的准备时取得身份、MCP 候选资格和旧槽位定向修改规则，以及 `agent-conversation-presentation` 中的固定入口、降灰与多方案入口状态。旧的未通过正文、独立生成进度和按来源排他规则不能与新路径同时生效。完成关联表、精确确认读写和旧路径删除后再推广 Current。

旧关闭错误的实例证据为 20110（`D-A6YBW-2`），错误文本与 `require_plan_executions_settled_at` 一致。旧实例随后已不在进程列表，登记进程组也没有列出成员；这是后续观察，不能证明首次退出时资源已停止，也不能代替原 owner 的使用锁与身份核验。
