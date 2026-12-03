## MODIFIED Requirements

### Requirement: 连接层以 ACP 为唯一协议并按协商结果启用能力

系统 SHALL 使用 ACP 作为与外部 Agent 的唯一连接协议，并 SHALL 在初始化协商后按实际结果启用版本与能力。系统 SHALL NOT 依据 Provider 名称、静态期望或历史成功推断版本或能力，也 SHALL NOT 为单一 Provider 建立独立的连接协议或私有传输路径。

#### Scenario: 协商出可用版本

- **WHEN** 客户端与外部 Agent 完成初始化
- **THEN** 系统 SHALL 记录实际协议版本，并在该 Agent 本次应用生命周期的首次成功初始化时从协商结果建立固定能力清单

#### Scenario: 协商失败或没有共同版本

- **WHEN** 初始化失败或双方没有共同版本
- **THEN** 系统 SHALL 失败关闭并保留诊断，不静默降级到未协商的私有路径

#### Scenario: 尚未稳定的协议版本

- **WHEN** 一个仍处于草案状态的协议版本可用
- **THEN** 系统 SHALL 通过显式开关启用，并保持既有稳定版本为默认

#### Scenario: 版本变化但能力契约仍成立

- **WHEN** Host 或客户端版本变化后完成新的 ACP 初始化，实际安装材料有效且对端仍满足适用的 Steering 能力与安全空闲契约
- **THEN** 该 Agent 的首次初始化 SHALL 按实际 Steering 契约建立支持结论，不因精确验证记录缺失或版本不匹配而关闭它
- **AND** 当前是否可操作 SHALL 继续由真实 Turn 和消息队列状态决定；系统 SHALL 分别保留实际运行版本与已有验证覆盖范围

#### Scenario: 支持记录不能代替协商

- **WHEN** 目录或历史证据记录了 Steering，但该 Agent 首次初始化未声明能力或不满足适用契约
- **THEN** Host SHALL 保持 Steering 不支持并保留原因，不从该记录、Agent 名称或历史成功补出能力
- **AND** 已成立的普通会话能力 SHALL 不因缺少 Steering 而失效

#### Scenario: 连接重建使用新的能力结果

- **WHEN** 已初始化的 Agent 在同一次应用运行中建立新的 ACP 连接，或 Connector 替换后端
- **THEN** Host SHALL 保留该 Agent 的固定能力清单，连接生命周期和协议兼容性继续独立处理
- **AND** 对端新增能力 SHALL 等下次应用重启后才启用；失去已有能力 SHALL 在相关操作处报告失败，不能因此重放已认领或结果未知的输入
- **AND** 对端缺少 Steering 安全空闲契约时 SHALL 不发送可能另起 Turn 的引导请求

## ADDED Requirements

### Requirement: Agent 在单次应用运行中固定首次成功初始化的能力

Agent 首次成功完成当前应用进程内的初始化后，Host SHALL 保存该 Agent 的固定能力清单，后续 Session、Turn 和新连接 SHALL 消费同一份清单。清单不跨应用重启。受管制品读取和固定能力探测 SHALL 复用 Agent 准备或初始化结果，不能从队列、Prompt 或子 Agent 准入路径重复运行。目录、历史证据和 Agent 名称不授予能力。

后续连接 SHALL 完成 ACP 协议版本初始化，并继续验证实际消息、连接身份和执行结果。后续连接的新增固定能力 SHALL 等应用重启后的首次初始化才生效。固定能力在当前对端已无法履行时，使用该能力 SHALL 报告原始错误或明确的契约不兼容，不能静默改写清单、重放请求或产生替代 Turn。Steering 安全空闲契约、真实权限和受管隔离仍属于实际操作的安全边界。支持结论、连接存活和当前 Session 可操作状态 SHALL 分别表示。

#### Scenario: 同一个 Agent 有多个会话或连续操作

- **WHEN** Agent 已初始化，并且多个 Session、后续 Turn、队列投影或受管委派使用该 Agent
- **THEN** 各入口 SHALL 复用同一份已确认的固定能力；队列投影 SHALL 复用同一份 Session 快照计算当前可用性
- **AND** 支持声明、模型范围和隔离探测 SHALL 不在每次使用时重复读取材料或启动探测进程；连接有效性、配置实际生效值与本轮状态 SHALL 由各自的执行 owner 验证
