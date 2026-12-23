## MODIFIED Requirements

### Requirement: 普通对话历史归 Provider 持有

Core SHALL 持久保存 Session/Provider 绑定、Turn 身份、配置与执行状态、治理事实及其轻量锚点、未决输入及交付事实。原生历史仍归 Provider。Core SHALL 独立持有本地可见历史。

#### Scenario: 首次启动存在旧 Session JSON

- **WHEN** 已登记的维护来源包含旧 Session JSON 或数据库，且业务尚未开放
- **THEN** 系统 SHALL 对明确登记的历史来源提供应保留的会话、Turn、终态及幂等不变量。已完成、失败或中止的旧 Turn 缺 outcome 时按已知终态恢复其 phase/outcome。正常业务库不保留旧 JSON 副本。

#### Scenario: 重启后读取原 Agent 历史

- **WHEN** Human 在 App 重启后打开已有 Provider 绑定的对话，且 Provider 声明并成功执行历史读取
- **THEN** 系统 SHALL 按原绑定及实际协议能力读回历史，补齐缺失的可见记录，读取不接纳或恢复执行 Turn。

### Requirement: 浏览会话仅恢复 Agent 历史

本地可见记录可离线浏览。原生历史读取 SHALL 绑定已有 Provider Session 和已协商读取能力。没有必要的缓存且资源已回收时仅为本次读取恢复原身份，普通刷新和资源回收通知不自动建立执行会话。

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
