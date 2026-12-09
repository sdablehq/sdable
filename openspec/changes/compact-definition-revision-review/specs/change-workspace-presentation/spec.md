## MODIFIED Requirements

### Requirement: 定义和运行分别呈现已采纳和待确认的修订

定义 SHALL 合并描述、OpenSpec、目标分支及 Git 观察、原则、Service 选择、关联 Change；定义中的 Description 与 OpenSpec SHALL 只呈现当前权威完整内容，SHALL NOT 呈现历史版本、修改前后对比或待确认提案正文。Running 的待处理描述编辑入口 SHALL 紧邻当前 Description，沿用既有保存、版本校验与意图交付边界，不属于修订提案对比。

运行 SHALL 保留阻塞处理与已决 WorkRound 与普通交互阻塞历史、当前待确认定义修订、路径、服务、资源、工作区占用和日志；已处理定义修订 SHALL 在运行页原位折叠保留，并从原提案与决定读取；记录页继续可读。

#### Scenario: 查看有待确认修订的定义

- **WHEN** Human 打开存在待确认定义修订的 Change 定义页
- **THEN** 定义页 SHALL 只显示当前权威 Description 与 OpenSpec 的完整最新内容
- **AND** 上一版内容、修改前后副本或待确认提案正文 SHALL NOT 在定义页重复渲染
- **AND** 当前待确认修订 SHALL 可在运行页读取

#### Scenario: 处理当前待确认修订

- **WHEN** Human 打开运行页且存在待确认定义修订
- **THEN** 运行页 SHALL 在同一个“等待 Human 决策”外框内以普通事项行统一呈现方案修订和 blocker，并以「查看修订详情」文字按钮打开共享的方案阅读 Dialog，在其中呈现该当前修订的修改前后值、待处理编辑（如有）和完整文档；正文 SHALL 不在运行页原地展开
- **AND** 事项行 SHALL 提供绑定同一提案身份和版本的确认操作栏，共享提交状态与失败语义；打开和关闭阅读 SHALL 不提交决定
- **AND** 提案尚在准备时，运行页 SHALL 在事项行右侧显示实际状态，待处理描述在 Dialog 中可读，并保留适用的取消与重试
- **AND** 已处理定义修订 SHALL 原位折叠保留，重新进入后从原 owner 回读；仍 SHALL 在记录中可读

#### Scenario: 修订采纳后展示完整最新内容

- **WHEN** Human 采纳定义修订
- **THEN** 定义页 SHALL 显示完整的最新 Description 与 OpenSpec 作为当前权威内容
- **AND** 定义页 SHALL NOT 展示 A→B→C 形式的修订链或历史版本堆叠
