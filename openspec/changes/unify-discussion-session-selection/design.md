## Context

`SessionStore` 已经拥有 Session、Turn、Transcript 与 `activeTurn` 投影，`AgentSession.createdStage` 也已在 Session 创建时冻结。前端同时保留 Discussion Draft、当前 Session 和基于 Mainline/ActionExecution 的执行解析，导致一个 Change 下的多 Session 事实无法稳定映射到单一主区域。

## Goals / Non-Goals

**Goals:**

- 让主区域当前内容、Rail 当前项和 Core 命令目标始终引用同一个 Session 身份。
- 保持 New Discussion Draft 为零持久事实，直到首条消息被接纳。
- 让所有 Session 同权，并以 stage 而非入口类型约束上下文漂移。
- 让运行指示完全可从 Turn 和 Session 重建。

**Non-Goals:**

- 不增加跨 Session 写锁、队列、Attempt ctx 或 generation。
- 不删除 ActionExecution，也不让其成为 Change、Attempt 或界面活动权威；ImplementChange MAY 作为独立后续 Change 所定义的持续执行合约。
- 不让后台 Session 自动抢占当前选择。

## Decisions

### Discussion 使用显式二态选择

Discussion 主区域只允许 `Draft(scope)` 或 `Established(sessionId)`。进入 Change Discussion 时先恢复当前仍属于该 Change 的显式 Session；否则选择该 scope 最近建立的非归档 Session；不存在时打开零 Session 的 Draft。点击 New Discussion 总是创建新的本地 Draft，不创建占位 Session。

New Discussion 的 scope 由入口唯一确定。Change Detail/Discussion 内入口创建 `Draft(Changes, ChangeId)`，并从当前 Change 的权威 `contextChangeIds` 快照继承直接关联上下文；Changes 总体 Rail 入口创建 `Draft(Changes, null)`，且关联上下文固定为空。界面不得在打开 Draft 前再次询问目标 Change 或关联 Change，也不得用上一次选择、当前 Board selection 或其他局部状态改变入口已经确定的 scope。

Discussion 是唯一用户可见的会话工作区术语，Session 是其中一条建立后可持久化的讨论。`ChatWorkspace` 等实现标识不构成产品模型，并不得通过 Tab、Rail、空态或动作投影成与 Discussion 并列的第二概念。

### Session 是 Turn 范围和 stage 的唯一来源

Session 持久化 Project、SessionSpace、Subject、创建 stage、Agent 与 Provider 会话配置。Turn 只持久化自身身份、所属 Session、事件、状态、Provider Turn、Action receipt 关联和结算信息。Host 在接纳 Turn 时校验 Change 当前 stage 与 Session 创建 stage 一致，并从 Session 与当前权威状态构建上下文。

### 普通 Session 替代 Mainline

Approve & Run 和 Resume 解析可用 Agent route 后创建一个普通 Change Session，并向它发送“推进当前阶段”的 Human command。该 Session 不拥有 Attempt；它只是一项执行尝试。其他同 stage Session 拥有相同能力，执行编排不得按 origin 查找或复用所谓 Mainline。

### Core Turn 投影活动，ActionExecution 不替代领域权威

Session running 来自该 Session 的非终态 Turn；Change running activity 来自其任一 Session 的非终态 Turn。ActionExecution 可关联 Session、Change 或 Attempt用于诊断、跳转或承载明确注册的持续执行合约，但任何消费者不得用其状态选择 Session、推导 Change lifecycle，或在没有该合约自身恢复语义时恢复 Turn。

### 选中 Rail 项与主区域形成一个 Surface

当前 Session Rail item 使用与主区域一致的背景、边框和层级，并通过负边距/连接边消除两者接缝。后台 Session 只更新自己的 running/unread 指示，不改变 `Established(sessionId)`。

Nav 与 Discussion Rail 使用同一个命名 Side Surface；Main 保持连续主工作 Surface：light 沿用同一阴影颜色向左右两侧投射深度，dark 按 application-visual-system 使用相邻底色且无装饰阴影；两种主题均不增加永久分隔 border。Session 的持久选择不直接决定连接样式：前端维护一个独立、可订阅的 Discussion 关联投影，只有当前 workspace target 为 Discussion 时才暴露 `connectedSessionId`。切换到 Board、Detail 或其他目标时，该投影立即断开，但不清除 `SessionStore` 中的 Session、Transcript 或 active Turn。

## Risks / Trade-offs

- [旧持久数据含 origin] → 新 schema 忽略未知字段；所有生产者和消费者同时删除 origin，零残留检查保证没有双轨。
- [历史 Turn 失去重复 Project/Attempt 字段] → 所属 Session 保留稳定 Project/Subject；既有字段通过反序列化兼容输入但不再写出，执行和投影只读取 Session。
- [stage 已变化的历史 Session 被继续发送] → Core 在 begin Turn 前比较 Session `createdStage` 与当前 Change stage，并失败关闭。
- [Approve & Run 成功但 UI 仍停留旧 Draft] → command result 返回创建的 Session，前端以该精确 ID 建立选择，不从 ActionExecution 或列表顺序猜测。
- [离开 Discussion 后旧 Session 仍视觉跨接 Main] → 连接态从独立 Discussion 目标 store 投影；非 Discussion target 强制输出 disconnected，同时保留后台 Session 的运行与未读事实。

## Scenario Coverage

- `Chat Draft 与 Agent Session 相互独立`：该标题沿用 Current Requirement 的匹配键；其产品语义统一称 Discussion Draft。Core projection 的零 Draft 测试、Tauri 首条消息失败回滚路径，以及 `chat-activity` 合约共同覆盖。
- `Turn 继承 Session 的固定范围`：Core stage 准入单元测试与 Tauri `register_active_agent_turn` 失败关闭覆盖。
- `Agent Turn 和权限请求按 Session 隔离`：SessionController 多 Session 测试、Chat surface identity 合约与 Session Rail activity 合约覆盖。
- `Session Rail 只投影...`：`session-rail-presentation` 覆盖恢复优先级、零 Session Draft、running/unread 优先级与 Terminal 过滤；`chat-governance` 覆盖 Rail/Main 连续 Surface 的静态合约。
- `New Discussion 入口直接建立确定范围的 Draft`：`chat-governance` 覆盖 Change 入口的精确 Subject 与继承上下文、总体入口的空 Subject 与空上下文，以及旧 Dialog/临时目标状态零残留。
- `Discussion 不是当前目标时断开 Session 连接`：`chat-governance` 覆盖独立关联 store、非 Chat target 归零、两侧共享 Surface；主题扩展待更新为 light 双向阴影、dark 无装饰阴影及连接面不受普通 selected token 覆盖。
- `Attempt 拥有 Workspace 和执行身份` 与 `Agent 写入采用协作式协调`：Approve/Resume native tests、普通 Session 创建测试及 Action resolution 合约覆盖；ActionExecution 不参与选择由 resolver 的输入边界和静态零残留检查证明。

## 2026-09-26 主题扩展验证边界

“Human 选择 Rail Session”和“Discussion 不是当前目标时断开 Session 连接”需增加双主题生产 CSS 检查：连接项和 Main 同底色、没有永久分隔 border、light 双侧共享阴影、dark 无装饰阴影；切换非 Discussion target 后保持原来的断开语义。对应计划见 [统一视觉 coverage](../unify-application-visual-system/coverage.md)。本次仅调整拟议表面规则，未修改选择 store、Session 身份或运行事实；旧双侧阴影测试不证明新的 dark 策略通过。
