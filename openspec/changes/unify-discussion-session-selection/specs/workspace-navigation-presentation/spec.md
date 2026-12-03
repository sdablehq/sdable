## MODIFIED Requirements

### Requirement: Session Rail 依据当前 Space 投影会话归属与注意状态

系统 SHALL 在当前 SessionSpace 的 Rail 中只呈现该 Space 的总体分组和受支持 Subject 分组。

Changes Rail SHALL 在每个非 Terminal Change 下保留全部非归档根 Session 及其从属子列表，并从 Core 的非终态 Turn 与 Host 受管子运行事实投影父会话运行指示，投影根会话的后台完成待查看状态。子 SHALL 只嵌套在所属父之下；子 Turn 和子日志不产生父或子的待查看状态，子运行 SHALL 不形成另一份根会话记录。系统 SHALL NOT 从 ActionExecution、界面请求或本地计时器反推 Session 运行事实。

Done Change 的 Session 身份与治理历史 SHALL 保留在 Core 和生命周期详情中，普通正文按 Agent 实际恢复结果显示，但 SHALL NOT 持续占据活跃 Rail。Delete 进入 Cancelled 前 SHALL 清除所属 Session 与对话；清理语义由 unify-change-deletion 定义。

#### Scenario: Change 进入 Terminal Stage

- **WHEN** Change 进入 Done 或 Cancelled
- **THEN** 其 Change 分组 SHALL 离开活跃 Session Rail 和 New Discussion 目标列表
- **AND** Done 的既有父子 Session 身份与治理生命周期历史 SHALL 保持可读，普通正文依赖 Agent 历史能力；显式 Delete 导致的 Cancelled SHALL 遵循既有删除合约，一并清理所属父子关系，不能遗留独立子记录

#### Scenario: 非 Terminal Change 中的 Session 已读且停止

- **WHEN** 非 Terminal Change 下的非归档根 Session 及其子均没有活动执行，且根会话没有后台完成待查看状态
- **THEN** 该 Session SHALL 继续保留在所属 Change 的 Rail 分组中
- **AND** SHALL NOT 显示运行中或待查看指示

#### Scenario: Session 同时具有活跃 Turn 和未读事件

- **WHEN** 同一根 Session 自身或其子有活动执行，且根会话有待查看结果
- **THEN** Rail SHALL 优先呈现运行中指示
- **AND** 父与子全部停止活动后根会话仍有待查看结果时 SHALL 呈现一个蓝点

### Requirement: 选中会话仅在 Discussion 为当前目标时与主区域连接

当前选择且当前目标为 Discussion 的 Session SHALL 使用与主区域相同的抬升 Surface，并跨过 Rail 自身的 padding 与列表裁剪边界，消除两者之间的视觉接缝。Nav 与 Discussion Rail SHALL 使用同一个低层 Side Surface，Main SHALL 保持连续主工作 Surface，并 SHALL 按 application-visual-system 投影：light 保留同一命名阴影颜色向左右两侧投射的深度，dark 使用相邻底色关系且无装饰阴影；这些常态分区 SHALL NOT 使用永久分隔 border。Session 与 Main 的连接态 SHALL 由独立的当前 Discussion 目标 store 保存和响应，不得只根据仍被选中的 Session 身份推断。未选择 Session 或当前目标不是 Discussion 时，Session SHALL 保持 Rail 层级。

#### Scenario: Human 选择 Rail Session

- **WHEN** Human 在 Rail 中选择一个已有 Session
- **THEN** 主区域 SHALL 展示该精确 Session；根会话展示 Transcript 与 Composer，子展示无 Composer 的只读详情，且所选 Rail 项 SHALL 与主区域形成连续 Surface
- **AND** Rail SHALL NOT 在主区域边缘保留永久 border 或独立向 Main 投影的分区阴影，其内边距或动画裁剪容器也 SHALL NOT 留下可见间隙
- **AND** 系统 SHALL NOT 展示 Draft、另一个 Session 或由 ActionExecution 推断的 Session

#### Scenario: Discussion 不是当前目标时断开 Session 连接

- **WHEN** Human 已选择一个 Session，随后将 Main 切换到 Board、Change Detail 或其他非 Discussion 目标
- **THEN** 独立 Discussion 关联 store SHALL 将 `connectedSessionId` 投影为空，Rail Session SHALL NOT 跨接 Main
- **AND** 导航 SHALL 保留 Core Session、治理事实、活动 Turn 和仍待查看的后台完成状态。普通会话正文继续由 Agent 持有，Sdable 的进程内展示缓存 SHALL NOT 因导航写入持久存储
- **AND** Nav 与 Discussion Rail SHALL 继续使用同一个低层 Side Surface，Main SHALL 在 light 下从中间向左右两侧投射共享阴影，在 dark 下使用同一主题表面关系且不投射装饰阴影
