## Why

应用重启后，Human 从 Change Detail 打开 Discussion 可能看到空白工作区，但 Core 随后继续由既有 Session 执行，Rail 中另一个 Session 同时显示运行中。当前界面把 Change 与 Discussion 表现为单一关系，而 Core 实际允许一个 Change 拥有多个 Session；展示选择、执行目标和活动指示因此可能分别从 Draft、Mainline 或 ActionExecution 推导。

## What Changes

- 将 Discussion 明确建模为一个显式选择的 Session 工作区：已有 Session 与空白 New Discussion Draft 互斥，主区域只展示当前选择。
- 将 Discussion（中文“讨论”）收束为唯一用户可见术语；Session 表示一条已建立的讨论，Chat 不再作为并列产品概念。
- New Discussion Draft 在首条 Human 消息被接纳前不创建任何 Session；建立后的 Session 插入对应 scope 顶部并成为当前选择。
- Change 内的 New Discussion 入口直接绑定当前 Change，并继承该 Change 已记录的直接关联 Change 上下文；Changes 总体入口直接打开不绑定 Subject、也不携带关联 Change 的 Draft。两者均不再经过目标或关联 Change 选择 Dialog。
- 删除 Mainline、Sidecar 与 DraftReview Session 分类；Approve & Run 创建普通 Running-stage Session 并发送初始 Human command。
- Session 固定记录创建 stage；Turn 仅引用 Session，不重复持久化 Project 或 Attempt 归属。
- Session 和 Change 的活动只从 Core 的非终态 Turn 投影；ActionExecution 仅作为操作回执，不参与 Session 选择、执行路由或生命周期反推。
- 让 Rail 中选中的 Session 以抬升、包裹并连接主区域的样式呈现，后台 Session 的活动不得抢占选择。
- 让 Nav 与 Discussion Rail 共享 Side Surface；light 由中间 Main 向左右投射同一阴影，dark 由主题表面明度表达空间关系且无装饰阴影；Session 与 Main 的连接只由独立的当前 Discussion 目标投影建立。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `agent-conversation`: 原提案在此说明多 Session Discussion 的 Draft、stage 与 Turn 继承语义；2026-09-28 职责重组后，这些语义继续由其 Current 承担。
- `managed-execution`: 原提案在此说明删除 Mainline 执行身份及普通 Session、Core activity、Action receipt 边界；此历史责任不因 Requirement 搬迁而改变。
- `workspace-navigation-presentation`: 原 delta 从 agent-conversation 迁入后，Rail 会话归属与注意状态由「Session Rail 依据当前 Space 投影会话归属与注意状态」承载，主区域连接由「选中会话仅在 Discussion 为当前目标时与主区域连接」承载。

## Impact

- 影响 Core Session/Turn schema、Session controller、Approve & Run / Resume 执行编排、Tauri command contract、Project projection、Discussion Rail 和相关 coverage。
- 持久化旧 Session 的 origin 字段不再读取或写入；不提供兼容路由、Mainline 回退或平行执行路径。
- 不新增 Change Stage、Attempt ctx、running 布尔字段、Session generation 或新的 ActionExecution 类型。
