# agent-collaboration/provider-cursor Specification

## Purpose

TBD - created by archiving change sdable-provider-acp-e24a1439ef6f. Update Purpose after archive.

## Requirements

### Requirement: Cursor 目录与会话档位映射

Cursor 适配器 SHALL 用本地官方 SDK 提供目录、模型身份及其可执行参数。Host 按调用作用域管理所取得的资源，正式发送按本轮快照核实模型配置。

#### Scenario: 首条消息前选择 Cursor 模型及其档位
- **WHEN** Composer 或 Settings 选定模型或快速改选
- **THEN** 使用 SDK 声明的对应模型参数，保留完整模型 ID、原生值和维度；迟到结果只归原选择。

#### Scenario: Cursor 只将速度编码在模型标识中
- **WHEN** SDK 返回完整模型标识及推理强度，未声明独立速度维度
- **THEN** 适配器 SHALL 保留完整模型标识与声明的参数，只展示 SDK 声明的维度。

#### Scenario: 草稿首发与发现资源收束
- **WHEN** 首条输入接纳、放弃草稿、Settings 查询结束或应用退出
- **THEN** Host SHALL 将草稿仍持有且适用的绑定交给正式会话，由当前持有方回收其余查询资源；旧作用域的迟到清理不能关闭正式执行。仅需目录时直接查询。

#### Scenario: Cursor 切换模型后确认依赖参数
- **WHEN** 首发或后续 Turn 使用所选模型与档位
- **THEN** 适配器 SHALL 按目标模型的 SDK 配置应用并核对所选参数，确认后发送。

#### Scenario: 目录中的选择在正式 Cursor 会话中失效
- **WHEN** 正式运行环境无法执行所选配置或拒绝该值
- **THEN** 适配器 SHALL 在派发前返回配置诊断并保留输入。Human 重选后按当前配置核实并发送。

### Requirement: cursor 的原生权限映射

所属适配器 SHALL 在本次 SDK 执行范围内核实沙箱、工具权限及审批策略。
#### Scenario: 应用与核实所选权限
- **WHEN** 新建或恢复会话准备发送
- **THEN** 当前 SDK 运行环境能执行所选意图时才可派发；需要 Human 的请求回到原 Turn，无法执行所需策略或缺少已验证自动 reviewer 时在启动或派发前拒绝相应意图。

### Requirement: Cursor 回放分离用户正文与附加块

Cursor 适配器 SHALL 在解码时恢复原提交的可见内容与有序附件。

#### Scenario: 回放 Cursor 附加块与用户同名标签
- **WHEN** Cursor 返回拆块或合并的用户消息，用户正文也可含 `<sdable>` 字样
- **THEN** Cursor Provider SHALL 根据对应提交及正文边界，仅移除 Sdable 自己发送的附加块和块间分隔，保留用户原文、换行和附件。界面只消费还原后的可见消息。

### Requirement: cursor 的输入上下文编码

适配器 SHALL 保留原提交的用户正文与附加上下文边界。
#### Scenario: 提交带原生上下文的输入
- **WHEN** 原输入及适用指令已获准交付
- **THEN** Cursor 适配器 SHALL 沿同一逻辑提交使用 SDK 可验证的输入或指令通道传递正文、附件与必要补充，回放保留可见原文及顺序。无法完整承载的同轮输入在任何部分写出前返回不适用。

### Requirement: cursor 的发现来源与设置动作

适配器 SHALL 提供官方 SDK 的可用性与实际认证状态，Settings 消费该来源。
#### Scenario: 读取本家配置
- **WHEN** 设置页检测 Cursor 或完成 SDK 账户登录
- **THEN** 本家 SHALL 以 SDK 自身的认证和模型可用性复查状态。已安装 CLI 或 IDE 的状态不能授予 SDK 会话能力。

### Requirement: Cursor SDK 追加以原 run 的投递回执与持久事件定位

Cursor 适配器 SHALL 对当前认领所绑定的本地 SDK run 发起追加。complete_delivered 确认投递，同一 run 中可唯一关联的持久 user 事件确定位置；Host 以原输入身份发布一个锚点。
#### Scenario: 原 run 中顺序追加同文输入
- **WHEN** SDK 接收活动 run 的追加并发出 user-message-appended，回执和对应持久事件先后到达
- **THEN** 适配器 SHALL 按本次认领和事件顺序关联记录，以 runId 和持久 seq 确定位置；重复通知只结算一次。同文输入分别占据各自位置，SDK 会话重开后保持相同顺序。
#### Scenario: 已交付但位置未持久或本次未交付
- **WHEN** 已交付后持久位置缺失、原 run 先结束、停止或连接中断
- **THEN** Host SHALL 保留已知投递事实，沿原 run 冷读核对并抑制重复发送。明确退回的输入按既有队列或停止规则处理；归属不明时保留诊断，其他 run 的事件不能补证本次位置。
