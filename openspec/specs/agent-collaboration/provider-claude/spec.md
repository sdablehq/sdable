# agent-collaboration/provider-claude Specification

## Purpose

TBD - created by archiving change sdable-provider-acp-e24a1439ef6f. Update Purpose after archive.

## Requirements

### Requirement: Claude 预会话模型发现

Claude 适配器 SHALL 使用原生临时发现会话读取模型目录与档位并协助 Host 关闭该资源。

#### Scenario: Human 在首条消息前选择 Claude Code 模型

- **WHEN** Human 为尚未建立 Session 的 Draft 选择 Claude Code
- **THEN** Host SHALL 通过临时 ACP discovery session 读取模型、推理强度和速度 config options
- **AND** discovery SHALL 在返回目录后通过 `session/close` 关闭且 SHALL NOT 调用 `session/delete`、写入 Sdable SessionStore、写入 Provider 持久化 transcript 或发送 Prompt
- **AND** Human SHALL 能在发送首条消息前从该目录选择能力

### Requirement: Claude 同轮投递保留有序用户内容

Claude 适配器 SHALL 在已验证的同轮投递路径保留原输入的内容和顺序，提供实时结算及恢复所需的归属。

#### Scenario: Claude 运行中追加图片
- **WHEN** 受管 Claude 正在执行 Turn，普通发送已可交付该图片，Human 在 Composer 追加一张图片，或在前后文字之间追加图片，原 Turn 到达可消费的安全边界
- **THEN** 在本次验收的受管连接上，Claude SHALL 在原 Turn 取得实际图片和该提交的有序用户内容，能够根据图像本身继续回答；Host SHALL 按原输入身份记录一次已确认投递。
- **AND** 重开会话后，输入 SHALL 仍归属原提交，按既有有序回放规则显示一次。SDK 可按需拆项，拆项不产生新的用户操作。

### Requirement: claude 的原生权限映射

所属适配器 SHALL 保留本家模式语义。

#### Scenario: 应用与核实所选权限

- **WHEN** 新建或恢复会话准备发送
- **THEN** approveForMe、requestApproval、fullAccess 分别映射到 auto、default、bypassPermissions。使用 config option 时 SHALL 核对 currentValue；使用原生模式切换时，须已声明并由原操作确认成功。

### Requirement: Claude 将已发布工具范围投影到会话设置

Claude 适配器 SHALL 在准备会话时配置工具范围。

#### Scenario: Claude Reviewer projects its published surface

- **WHEN** a Claude Evidence Review Turn publishes the formal result tool
- **THEN** Host SHALL configure the Claude session so the published tool call does not require a Human permission decision
- **AND** the Reviewer SHALL still be denied every residual permission request

### Requirement: claude 的输入上下文编码

适配器 SHALL 保留原提交的用户正文与附加上下文边界。

#### Scenario: 提交带原生上下文的输入

- **WHEN** 原输入及适用指令已获准交付
- **THEN** 使用已验证的原生指令与钩子。用户正文与额外材料 SHALL 可分别核对。

### Requirement: claude 的内部重试证据

适配器 SHALL 分别解释已验证运行版本的过程通知与最终响应。

#### Scenario: 重试尚在进行或已收到最终响应

- **WHEN** 本家契约能关联消息与原操作
- **THEN** 适配器 SHALL 区分重试中、恢复和最终失败，保留原始原因；证据不足时保留未知。

### Requirement: claude 的受管连接器制品

受管接入 SHALL 使用目录登记的上游 ACP 原包。

#### Scenario: 校验受管原包

- **WHEN** 安装或显式升级本家受管连接器
- **THEN** 适配器 SHALL 核对目录登记的上游原包身份。

### Requirement: claude 的发现来源与设置动作

适配器 SHALL 交付实际来源和可执行动作，供 Settings 投影。

#### Scenario: 读取本家配置

- **WHEN** 设置页请求当前入口和可用操作
- **THEN** 本家 SHALL 按登记来源提供结果。检测一个声明来源；按实际方式提供账户登录或密钥输入。
