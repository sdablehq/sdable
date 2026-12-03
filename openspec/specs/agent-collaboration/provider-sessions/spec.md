# agent-collaboration/provider-sessions Specification

## Purpose

规定产品 Session 如何绑定和恢复原 Provider Session，并读取原身份的历史。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: 会话按 Operation 隔离且在 Operation 内保持稳定绑定

系统 SHALL 由 Core 定义 Operation 边界并决定每个 Operation 的 Session 与上下文范围。新 Operation SHALL 只携带权威材料，不携带被废弃的讨论上下文；同一 Operation 内的多个 Turn SHALL 保留同一 provider session 身份，并 SHALL NOT 因工具面变化而重建。已经按闲置回收契约完整释放的运行资源 SHALL 在下一次实际使用时按协商能力恢复原 Provider Session，资源释放本身 SHALL NOT 创建新 Operation。

#### Scenario: 进入新的执行 Operation

- **WHEN** Change 从讨论进入执行
- **THEN** 系统 SHALL 建立新的 Session 与 provider session，其上下文只包含 confirmed Definition、工作区事实、有效决策与执行结果

#### Scenario: 同一 Operation 连续工作

- **WHEN** 同一 Operation 内连续发送多个 Turn
- **THEN** 系统 SHALL 保留同一 provider session 身份；原运行资源仍存活且满足当前配置时 SHALL 直接复用，不重建连接或重新加载会话
- **AND** 原运行资源已经按闲置回收契约完整释放时 SHALL 沿原身份恢复，SHALL NOT 建立替代对话
- **AND** 每个新 Turn 重新计算工具面并经同一稳定工具桥准入；工具变化不重建仍有效的 Provider Session。

#### Scenario: 恢复中断的工作

- **WHEN** Host 重启或连接中断后继续原 Operation
- **THEN** 系统 SHALL 从权威材料恢复，不依赖历史会话存活，也不把旧讨论重新注入执行上下文

### Requirement: Agent 可用性约束对话操作

断连不影响已持久的会话与治理事实读取。空白会话浏览 SHALL 不建立 Provider 连接，实际输入按当次准入准备。

#### Scenario: Agent 在对话期间断开连接

- **WHEN** 已配置的 Agent 变为不可用
- **THEN** 系统 SHALL 浏览不自动重连；显式发送可恢复原绑定，失败不派发并保留本次诊断。

### Requirement: 普通对话历史归 Provider 持有

Core SHALL 持久保存 Session/Provider 绑定、Turn 身份、配置与执行状态、治理事实及其轻量锚点、未决输入及交付事实。普通正文历史由 Provider 持有；Host 可在进程内缓存已读取内容，Core 不保存普通全文 checkpoint 或历史分支副本。

#### Scenario: 首次启动存在旧 Session JSON

- **WHEN** 已登记的维护来源包含旧 Session JSON 或数据库，且业务尚未开放
- **THEN** 系统 SHALL 对明确登记的历史来源提供应保留的会话、Turn、终态及幂等不变量。已完成、失败或中止的旧 Turn 缺 outcome 时按已知终态恢复其 phase/outcome。正常业务库不保留整份正文或双写 JSON。

#### Scenario: 重启后读取原 Agent 历史

- **WHEN** Human 在 App 重启后打开已有 Provider 绑定的对话，且 Provider 声明并成功执行历史读取
- **THEN** 系统 SHALL 按原绑定及实际协议能力读回历史，正文只入进程缓存，读取不接纳或恢复执行 Turn。

### Requirement: 会话恢复保留原身份并明确可重试失败

模型调整、历史读取与恢复 SHALL 作用于原 Provider Session。恢复失败保留原身份、可读材料与实际原因。

#### Scenario: 模型切换恢复失败保留原 Provider 身份

- **WHEN** Codex、Claude Code、OpenCode 或 Cursor 的模型切换请求需要恢复原对话，但恢复能力缺失、原写入者未确认释放或恢复失败
- **THEN** 系统 SHALL 支持的 Provider 无恢复能力、原 writer 未释放或恢复失败时不发送本次 Prompt，也不创建替代会话或争抢原 writer。

#### Scenario: 历史读取失败后展示原因并显式重试

- **WHEN** 原对话历史读取超时、连接中断，或 Provider 明确拒绝读取原会话
- **THEN** 系统 SHALL 超时或断连不足以认定历史永久丢失，可重试时仍指原会话；普通刷新不重连、不注入旧正文重放。

#### Scenario: 闲置回收后恢复原会话

- **WHEN** 会话运行资源已经完整回收，Human 随后发送新的普通消息或显式读取原会话历史
- **THEN** 系统 SHALL 完整回收后按原工作区与绑定恢复。只读恢复使用原权限快照，发送依新 Turn 的输入与准入只派发一次；失败不换身份或恢复暂停队列。

### Requirement: Agent 历史按协议提供的消息边界重组
Host SHALL 按原生历史提供的消息边界及已观察顺序投影用户内容。可选 messageId 用于本次读取的分组。

#### Scenario: 不同消息 ID 的输入连续返回
- **WHEN** 两个不同 messageId 连续出现
- **THEN** Host SHALL 分别显示两条消息并保持返回顺序。

#### Scenario: 同一消息的正文与图片分块返回
- **WHEN** 同一消息 ID 的图文分块返回，其间有控制更新
- **THEN** Host SHALL 将实际返回的内容保留在同一输入事件。

#### Scenario: Provider 没有提供消息 ID
- **WHEN** 用户块没有 messageId
- **THEN** Host SHALL 按实际可证明的边界与顺序展示已有内容。

#### Scenario: 再次加载使用不同 Provider 消息 ID
- **WHEN** 再次读取时临时 ID 改变
- **THEN** Host SHALL 用本次 ID 归组，仅以确切提交关联恢复业务身份；原 Session、Turn 和来源保持有效。

### Requirement: 浏览会话仅恢复 Agent 历史

历史读取 SHALL 绑定已有 Provider Session 和已协商读取能力。没有必要的缓存且资源已回收时仅为本次读取恢复原身份，普通刷新和资源回收通知不自动建立执行会话。

#### Scenario: 打开已有 Session 或空白 Chat

- **WHEN** Human 打开已绑定的会话或空白 Draft
- **THEN** 系统 SHALL 打开已有 Session 时只按实际需要读取其历史；空白草稿、语言或未提交选择不建立正式会话。

#### Scenario: 显式连接失败并重试

- **WHEN** 原会话历史恢复失败
- **THEN** 系统 SHALL 对原身份保留失败原因和显式重试，重试不建立替代会话或恢复业务执行。

#### Scenario: 已验证 Agent 尚未连接

- **WHEN** Agent 当前配置与模型目录已经验证，但所需运行资源尚未连接
- **THEN** 系统 SHALL 已经验证的 Agent 无 live connection 时按历史读取需要连接原会话；不因仅进入页面而改变业务准入。

#### Scenario: 回收通知不反向预热会话

- **WHEN** 已展示的会话运行资源因闲置被回收，界面收到连接事实变化或进行普通刷新
- **THEN** Host SHALL 暴露实际回收事实，普通刷新或回收通知不得重新取得资源；后续显式读取和新消息分别走历史读取与 Turn 准入。

#### Scenario: 有缓存的会话返回前台

- **WHEN** 已打开的会话只因窗口重新获得焦点或恢复可见而返回前台，且同身份展示缓存仍可用
- **THEN** Host SHALL 复用同身份缓存并接收可用增量；焦点或可见性变化本身不读取任何 ACP 历史或恢复资源。重新打开或切换已有 Session 才按有界最新页读取；权限、队列、连接和治理事实单独同步。

### Requirement: Codex 用户历史中的内嵌图片标记原位映射为 ACP 图片

Codex Provider SHALL 将同一用户消息回放正文中每个完整且携带可解码内嵌图片数据的 `[@image](...)` 转为标准 ACP image，保留图片的 MIME、数据、原始相对位置以及标记外文字。普通用户手写的有效标记适用同一规则。

#### Scenario: 单独、行内或多个标记
- **WHEN** Codex 用户正文只有一个有效标记，或正文在 A、B 之间及末尾含有有效标记
- **THEN** 共享层 SHALL 在同一用户消息中分别收到一个 ACP image，或按源顺序收到 A、image、B、image；每个有效标记只生成一张图。

#### Scenario: 无效标记与有效图片共存
- **WHEN** 正文包含无效标记、空目标、仅外部地址或本地路径，同时含有另一个有效标记或原生图片
- **THEN** Codex Provider SHALL 保留无法转换的原文，其他图片继续按其位置返回；转换不触发读取外部地址或本地文件。
