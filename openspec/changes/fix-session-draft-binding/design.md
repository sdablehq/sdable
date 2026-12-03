# Draft 绑定与手势归属

## 问题归集与证据

| 现象 / 触发 | 最早错误环节 | 责任与关联路径 | 证据 |
| --- | --- | --- | --- |
| 拖放后先显示 Change 绑定，派生 click 延后到达则变成总体讨论 | pointerup 后用零延时 timer 清空点击抑制；click 再调用 openNewSession | useProjectEntrySessionActions 拥有拖放；ProjectEntry 原来分别判断 Changes / Behavior 点击 | 普通浏览器拖放、提交和失败重试均通过；扣留一次真实拖放产生的 click，等绑定渲染后释放，原实现丢失 .chat-workspace--change |
| 界面和提交必须保持同一绑定 | 不增加第二份可变绑定，显式交接现有 ChatDraft | ChatSurface 的 draft 供 ProjectChatWorkspace 展示；同一 pendingSessionRequest 对象供首条提交 | 断言空态标题、实际 IPC Subject / trigger / contextChangeIds、接纳后的 Rail 分组 |

本地只读存储发现近期 Changes 总体 Session，不能单凭这些记录反推 Human 的拖放时序。原生 App 的具体派发顺序尚未采集，不把合成事件调度当作原生复现。

## 统一修法

- 复用现有 pointer / dragging / suppressNewSessionClick，不新增计时器、全局控制面或持久字段。
- 新 pointerdown 开始独立手势并重置抑制；超过现有拖放阈值即抑制该手势的 pointer click。pointerup / cancel 清理拖线，不用时间推断手势结束后的点击归属。
- Changes 与 Behavior 的 New Session click 都进入同一个 handler。键盘激活仍可独立打开普通 Draft。
- ProjectChatWorkspace 直接从 ChatSurface.draft 取得展示绑定，删除重复 pendingSession prop；首条发送显式接收界面持有的同一 ChatDraft 对象。自动完善方案继续传入其创建的 Draft。
- Host/Core 的 SessionSubject 校验、原子保存、不可变范围及失败重试语义保持原状。修复不重绑定既有 Session。

## 成熟方案与验证边界

使用 React 的[每份状态只有一个 owner](https://react.dev/learn/sharing-state-between-components)方式，沿用 Draft；不以同步第二份状态解决展示与提交一致性。W3C [Pointer Events 的 click 派发](https://www.w3.org/TR/pointerevents3/#the-click-auxclick-and-contextmenu-events)明确捕获后的 click 仍可发给捕获目标，释放 pointer capture 不是取消 click。本地采用手势状态判断，而不假设计时器先后能代表独立 Human 输入。

验证覆盖普通拖放、延后派生 click、首条提交、接纳前失败与重试、后续独立鼠标/键盘新建。生产前端和真实浏览器指针事件参与；IPC 返回和延后 click 调度为显式 fixture。真实 Agent、原生 App 和 Human Accept 分别保留为未验证边界。
