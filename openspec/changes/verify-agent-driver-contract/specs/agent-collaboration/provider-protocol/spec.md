## MODIFIED Requirements

### Requirement: 本地 Agent 按执行绑定选择正式接入路径

Host SHALL 按注册的 Provider 实例及接入路径（ACP 或官方 SDK）建立运行绑定，持有运行资源。打开会话后，发送、读取历史、追加、交互回应、取消、恢复与关闭 SHALL 沿本次获取的驱动绑定操作，核对原会话、原执行及适用能力。Provider 解释本家操作、位置证据和诊断。ACP 路径复用标准编解码与协商，SDK 路径在所属适配器内使用官方客户端及原生执行句柄。

#### Scenario: Provider 支持 Session resume

- **WHEN** 已连接 Agent 在 ACP 初始化时声明 `session/resume` 且持久化 Provider Session 的 Workspace 身份仍匹配
- **THEN** 系统 SHALL 同工作区原绑定声明 resume 且适用时可显式恢复同一 Provider Session，分别报告续聊与历史可回放。

#### Scenario: Provider 不支持 Session resume

- **WHEN** 已连接 Agent 同时缺少 `session/load` 与 `session/resume`，或既有 Provider Session 无法安全恢复
- **THEN** 系统 SHALL 无 load/resume 或无法安全恢复时保留原身份与原因，不新建替代会话、不从本地正文补造、不在重启后续派。

#### Scenario: Provider 请求 Permission

- **WHEN** ACP Provider 在 Turn 中请求文件系统、命令或 Tool Permission
- **THEN** 系统 SHALL 只沿原请求的真实操作、选项和范围回应，验证 Session/Turn/角色与选项，原生批准不改变领域权限，不单凭路径在项目外拒绝正常原生请求。

#### Scenario: Provider 能力不完整

- **WHEN** 一个已发现 Provider 无法证明文本流、结构化 Tool 生命周期、Stop、错误分类、持久化往返和 Session continuation 的完整合约
- **THEN** 系统 SHALL 缺少文本、工具生命周期、Stop、错误、持久化往返或 continuation 证明时仅允许配置/检测，不授予 Chat-capable。

#### Scenario: 协议版本不被支持

- **WHEN** Agent 在初始化时协商出本 Host 未实现的协议版本，或没有返回版本
- **THEN** Host SHALL 失败关闭并报告协商到的版本与支持版本
- **AND** SHALL NOT 使用未协商的私有路径继续连接

#### Scenario: 断开的旧连接收到迟到事实

- **WHEN** 同一 Sdable Session 已绑定新连接，旧连接的对端请求或结果迟到
- **THEN** Host SHALL 保持原连接和原操作的归属，只向有效原请求回应，迟到事实不能结算新操作。

#### Scenario: 同一业务动作在不同运行绑定上执行
- **WHEN** 页面提交同轮输入，实际绑定为一个支持该动作的 ACP 或 SDK 执行
- **THEN** Host SHALL 沿原绑定结算同一认领，根据适配器报告的消费事实和输出位置发布锚点，运行绑定失效时保留原归属与诊断。

#### Scenario: 不同驱动处理同一组操作

- **WHEN** 会话分别从 ACP、Cursor SDK 或另一已登记的驱动打开，随后发送、读历史、追加和关闭
- **THEN** 每项调用 SHALL 仅抵达获取时选中的驱动，保留原生会话标识、回执和终止原因
- **AND** 驱动缺少所需能力时 SHALL 明确报告该操作不可用，不能换用另一驱动、回退为普通发送或误报关闭成功

#### Scenario: 连接替换期间双向操作仍在等待

- **WHEN** 新旧连接复用请求编号，旧连接收到同编号反向请求、迟到响应或退出
- **THEN** 反向请求 SHALL 只交给原连接上适用的会话处理，响应只完成同连接同方向的等待者
- **AND** 旧连接断开 SHALL 结束其全部未决等待并报告断连，新连接继续独立处理

#### Scenario: 带字符串编号的反向查询与取消

- **WHEN** 受管连接在提示期间发送带有字符串编号的 `_sdable/notifications` 请求，或在其处理期间超时、取消、结束会话
- **THEN** 协议层 SHALL 原样保留编号和查询参数并按原生会话交付，回复沿原连接返回
- **AND** 取消和迟到结果 SHALL NOT 完成其他请求、替换新轮次的响应或确认业务事实

## ADDED Requirements

### Requirement: 本轮模型选项的生效结果可追溯到当前会话

Host SHALL 区分目录声明、连接协商和当前原生会话已核实的配置。只有当前适用的会话结果能确认本轮模型或选项生效。

#### Scenario: 选择被拒或无法核实

- **WHEN** 目录列出某项选择，但连接未声明支持、明确不支持、修改失败或会话无法确认该值
- **THEN** Host SHALL 依实际证据区分未知、不支持和失败，不把目录值或请求值报告为已生效
- **AND** 要求发送前核实的参数未能确认时 SHALL 保留原输入与原因，不携未核实的选择继续发送

#### Scenario: 切换模型或重新建立连接

- **WHEN** 模型、连接或原生会话已改变，旧观察随后到达
- **THEN** Host SHALL 仅以当前适用的能力和会话观察确认生效值，旧结果不得补齐缺失的确认或覆盖新结果
