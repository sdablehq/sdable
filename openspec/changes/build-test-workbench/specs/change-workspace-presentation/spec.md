## MODIFIED Requirements

### Requirement: 删除操作展示真实清理步骤
删除与移除 dialog SHALL 只展示操作标题、说明、进度、错误及动作，不重复展示顶层 Change 名称。确认后 SHALL 从 Core 持久化清理进度投影有序步骤，使用用户可读的名称。Host SHALL 在持久化步骤推进后通知既有投影订阅；UI SHALL NOT 通过时间模拟完成进度或控制清理顺序。

#### Scenario: 确认删除
- **WHEN** Human 打开删除或移除确认
- **THEN** dialog SHALL 不展示顶部 Change 名称，并保留既有操作说明与确认边界

#### Scenario: 清理逐步执行
- **WHEN** Human 确认操作且清理仍在执行
- **THEN** dialog SHALL 显示停止执行与会话、释放运行资源、移除工作目录、清除会话内容、清除无引用材料、清除记录并保存结果的有序步骤；前五项 SHALL 对应 Core 当前持久化 CleanupStep，最终项 SHALL 只在操作结果已提交后完成，不从已删除的执行或交付实体补造步骤
- **AND** 仅持久化确认过的步骤 SHALL 显示完成，当前步骤 SHALL 显示动态活动指示，后续步骤 SHALL 显示待处理
- **AND** 准入等待和会话停止 SHALL 统一显示为停止执行；最终结果提交前 SHALL NOT 显示全部成功

#### Scenario: 失败和恢复
- **WHEN** 清理失败后 Human 重试或重新打开 dialog
- **THEN** UI SHALL 从持久化日志恢复完成前缀，并保留错误及可重试动作
- **AND** 未确认完成的步骤 SHALL NOT 显示成功；重试 SHALL 使用既有 Delete/Remove 身份与恢复边界

#### Scenario: 同步清理从异步命令执行
- **WHEN** Delete 或 Remove 从异步命令调用同步 Provider 清理
- **THEN** Host SHALL 在阻塞工作线程执行同步清理并等待任务结果，不在异步执行线程中嵌套阻塞运行时
- **AND** 工作任务异常 SHALL 返回可显示的错误并保留已有清理完成前缀，不遗留永不完成的命令响应

#### Scenario: 清理围栏保持真实停止能力
- **WHEN** Change 有待恢复清理请求
- **THEN** Stop SHALL 保持根据真实执行活动推导的能力，已停止 SHALL NOT 被覆盖为可停止
- **AND** Delete 清理 SHALL 仅提供 Delete 重试而非 Remove；Remove 清理 SHALL 仅提供 Remove 重试

### Requirement: 详情按阶段选择首次页签并保留已选位置

系统 SHALL 保持四个二级页签的固定顺序。首次打开 SHALL 按 Draft 定义、Running 运行、Ready 与 Done 需求与验收、Cancelled 记录选择页签；已选择页签 SHALL 在阶段刷新及再次打开时保留，显式定向导航除外。

#### Scenario: 首次打开与阶段刷新
- **WHEN** 用户首次打开各阶段 Change，或阅读期间阶段刷新
- **THEN** 首次选择 SHALL 使用阶段默认值，已选择页签 SHALL 保留；显式查看待办 SHALL 定位其所属页签

系统 SHALL 仅在存在当前待办、异常或集成、收尾进度时展示快捷状态栏。摘要 SHALL 只投影 Core runtime state、integrity 与定义修订，SHALL NOT 推导执行百分比、Accept 资格或自动执行操作。缺失投影 SHALL 不显示快捷栏；现有读取失败 SHALL 保持错误与重试入口。普通 Draft、执行中、等待运行及首次读取的 Done、Cancelled SHALL 不常驻快捷栏。尚无提案或已确认待应用的定义修订 SHALL 不单独触发提示，实际 attention SHALL 保留。

### Requirement: 快捷状态摘要显示当前事项并定向导航

快捷栏 SHALL 按当前事项决定是否呈现及导航位置，保留可展开原因、布局与减少动画设置。

#### Scenario: 状态与证明摘要
- **WHEN** Core 投影 attention、待确认定义提案、等待验收、准备或验收恢复、状态不一致
- **THEN** 摘要 SHALL 持续显示当前事项，不一致 SHALL 优先，当前运行 attention SHALL 不被定义修订遮蔽；attention SHALL 默认显示“有待处理事项”，有 reason 时 SHALL 允许点击标题展开原文，不直接用原因替换标题
- **AND** 仅等待验收 SHALL 附加当前 Requirement 身份对应的 Core 证明计数，缺失项计为未检查，空集合 SHALL 不宣称全部通过；导航 SHALL 在目标页签与其他页签保持相同入口及布局，谓语“查看”或“View”后的页签名 SHALL 单独加下划线

#### Scenario: 原因按需展开与跨页签稳定导航
- **WHEN** 当前 attention 带有长 reason，用户展开或收起原因并切换详情页签
- **THEN** 原因 SHALL 默认折叠，标题 SHALL 保持“有待处理事项”，鼠标和键盘 SHALL 可展开完整原文；无 reason 时 SHALL 不提供空展开入口
- **AND** 同一事项的展开状态 SHALL 在页签切换和普通刷新中保持，原因或执行身份变化后 SHALL 默认折叠
- **AND** 同宽度下仅切换页签 SHALL 不改变快捷栏高度或主卡位置；导航目标 SHALL 使用实际页签名并仅给该名加下划线，点击 SHALL 继续进入原导航入口

#### Scenario: 普通状态不占据快捷栏
- **WHEN** 投影未读取、Draft 可编辑、Running 正常执行或等待运行、初次进入 Done 或 Cancelled，且不存在当前待办或异常
- **THEN** 快捷栏 SHALL 隐藏且不预留自身高度，原有阶段、正文、操作与读取错误入口 SHALL 保留

#### Scenario: 快捷状态栏浮出与主卡落定
- **WHEN** 用户进入详情并显示状态摘要
- **THEN** 小卡 SHALL 从下方向上浮出，主卡 SHALL 从上方向下落定；小卡下半部 SHALL 被前景主卡遮住，不留分离间距，露出内容 SHALL 不被遮挡；长状态 SHALL 换行且正文仍可滚动
- **AND** 减少动画设置 SHALL 直接显示最终布局；状态更新 SHALL 只更新现有投影与导航，不重播进场动画或改变页签选择

### Requirement: 快捷栏按操作生命周期呈现进度与终态反馈

快捷栏 SHALL 呈现本次操作的进度和短暂终态反馈，及时替换或清理旧反馈。

#### Scenario: 后台进度与终态短暂停留
- **WHEN** 同一详情挂载期间观察到 awaitingRun 转为 executing，或 Ready 转为 Done，或非终结阶段转为 Cancelled
- **THEN** 快捷栏 SHALL 分别显示启动完成、已完成验收或已取消，停留 3 秒后隐藏；集成与收尾期间 SHALL 显示无导航按钮的进度
- **AND** executing 转为 awaitingRun SHALL 仅报告本次执行已结束，不推断成功或用户停止；失败、异常和待办 SHALL 优先且不自动消失

#### Scenario: 终态反馈被替换与清理
- **WHEN** 终态停留期间出现新进度或待办、切换 Change、离开后重新打开，或投影缺失
- **THEN** 新事项 SHALL 立即替换旧反馈，旧计时器 SHALL 清理；重新挂载或首次读取终态 SHALL 不重播，普通刷新及语言或页签切换 SHALL 不延长 3 秒期限
- **AND** 终态停留 SHALL 只属于界面反馈，不写入 Core、持久化生命周期或推断 Human Accept
