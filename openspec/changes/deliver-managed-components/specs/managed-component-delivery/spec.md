## ADDED Requirements

### Requirement: 安装更新与卸载保持原子

安装与更新 SHALL 通过暂存目录与原子切换发布，失败 SHALL 回滚到既有版本。卸载 SHALL 仅移除该组件自身，SHALL NOT 影响其他受管组件、运行时根目录或用户项目内容。

#### Scenario: 更新中断

- **WHEN** 更新在解包或验证阶段中断
- **THEN** 系统 SHALL 保留既有可运行版本
- **AND** SHALL NOT 留下半成品被当作已安装

#### Scenario: 卸载一个组件

- **WHEN** 用户卸载一个未被引用的受管组件
- **THEN** 系统 SHALL 只移除该组件的版本目录
- **AND** 其他组件与其状态 SHALL 保持不变

### Requirement: 被引用的组件不可卸载

当受管组件被未结算的执行引用时，系统 SHALL 拒绝卸载并指明引用来源；引用结算后 SHALL 允许卸载。该保护 SHALL 适用于所有受管组件，SHALL NOT 限定于特定组件类型。

#### Scenario: 运行中引用阻止卸载

- **WHEN** 一个组件仍被未结算的 Service 或执行引用，用户请求卸载
- **THEN** 系统 SHALL 拒绝卸载并说明引用来源
- **AND** SHALL NOT 终止该引用的执行

#### Scenario: 引用结算后允许卸载

- **WHEN** 引用已结算且组件未被其他执行使用
- **THEN** 卸载 SHALL 被允许

### Requirement: 缺失是状态而不是错误

任何受管组件缺失或版本不符时，系统 SHALL 呈现可恢复的未就绪状态与安装或更新入口，SHALL NOT 将其表示为操作错误。该状态 SHALL 区分未安装、有可用更新与依赖未满足三种情形。

#### Scenario: 组件缺失时启动依赖它的执行

- **WHEN** 启动的操作需要一个尚未安装的受管组件
- **THEN** 系统 SHALL 返回未就绪状态并指明缺失的组件
- **AND** SHALL 提供该组件的安装入口，下载 SHALL 仅由 Human 显式触发
- **AND** SHALL NOT 以错误结束该操作，也 SHALL NOT 在执行路径静默下载

#### Scenario: 版本不符

- **WHEN** 已安装版本与所需版本不一致
- **THEN** 状态 SHALL 区分需要更新的情形
- **AND** SHALL 提供更新入口而非要求重装应用

#### Scenario: 依赖未满足

- **WHEN** 组件已安装但其依赖条件未满足
- **THEN** 状态 SHALL 指明缺失的依赖与可配置项
- **AND** 安装或更新入口 SHALL NOT 被呈现为可用操作

### Requirement: 缺失提示限定在所属上下文

缺失与引导 SHALL 出现在需要该组件的上下文，SHALL NOT 与其他界面混叠或重复呈现。同一缺失状态被多个界面引用时，SHALL 只呈现一个可操作入口，其他位置 SHALL 引用同一状态而不是复制文案。

#### Scenario: Preview 组件缺失

- **WHEN** Preview 相关操作缺少所需组件
- **THEN** 提示 SHALL 出现在 Preview 或设置中的组件入口
- **AND** 无关的项目列表或会话界面 SHALL NOT 出现该提示

#### Scenario: 同一缺失被多处依赖

- **WHEN** 多个界面同时依赖同一个缺失组件
- **THEN** 系统 SHALL 只呈现一个可操作入口
- **AND** 其他位置 SHALL 读取同一状态而不是各自维护文案

### Requirement: 受管组件按用途分组声明

系统 SHALL 将受管组件按用途分组声明为基础组与预览组。基础组 SHALL 恰好声明一个组件，并 SHALL 被同一执行范围内的全部服务目标共享；预览组 SHALL 为每个预览能力声明一项。分组 SHALL 决定组件在设置中的归属与启动要求的层次，SHALL NOT 改变 Preview 协议语义或组件自身的执行语义。

#### Scenario: 基础组只有一个组件

- **WHEN** 系统列举受管组件
- **THEN** 基础组 SHALL 恰好包含一个组件
- **AND** 该组件 SHALL 被同一执行范围内的全部服务目标共享

#### Scenario: 分组决定设置中的归属

- **WHEN** Human 查看 Preview 设置中的组件区域
- **THEN** 组件 SHALL 按基础组与预览组归属呈现
- **AND** SHALL NOT 在既有的工作区与环境包分区之外新增并列分区

### Requirement: 组件状态只在启动时解析

系统 SHALL 仅在实际启动请求中解析受管组件的安装与版本状态。组件缺失或版本不符时，系统 SHALL 以可恢复状态呈现并给出该组件的安装入口，SHALL NOT 要求重装应用，也 SHALL NOT 在 Change 区域形成错误。

#### Scenario: 启动时基础组件缺失

- **WHEN** 启动请求通过了服务目标与关联检查，但基础组组件尚未安装
- **THEN** 系统 SHALL 返回未就绪状态并指明缺失的基础组件
- **AND** SHALL 提供该组件的安装入口
- **AND** SHALL NOT 以错误结束该启动请求

#### Scenario: 启动时目标专属组件缺失

- **WHEN** 启动请求通过检查，但某个服务目标所需的预览组件尚未安装
- **THEN** 状态 SHALL 指明该服务目标与缺失的组件
- **AND** 其他已安装组件 SHALL 保持不变

### Requirement: Tilt 固定上游资产独立分发并跨 App 复用

Tilt SHALL 以已验证的固定上游版本、平台、架构、原始来源及实际资产摘要作为交付依据，保留必要许可证和来源说明，并继续满足本能力的签名、大小、完整性及原子安装约束。同一不可变资产 SHALL 可被多个声明支持它的 App 发布引用；App 版本变化 SHALL NOT 本身导致资产重建、重复上传或重新安装。资产身份与字节 SHALL 保持一致，SHALL NOT 在既有身份或地址下静默替换内容。

#### Scenario: 多个 App 发布复用相同 Tilt 资产

- **WHEN** 两个 App 发布声明支持同一上游版本、平台与摘要的 Tilt 资产
- **THEN** 发布流程 SHALL 引用同一不可变资产，本机已验证且兼容的安装 SHALL 保持可用
- **AND** SHALL NOT 仅因 App 版本改变重新下载或覆盖该安装

#### Scenario: Tilt 安装失败不回退 App 内嵌材料

- **WHEN** Tilt 来源不可读、签名或摘要不符、平台不匹配，或安装在提交前中断
- **THEN** Host SHALL 不发布失败材料并保留最近已提交安装，缺失时 SHALL 保持可恢复的未安装状态
- **AND** SHALL NOT 静默改用 App 内嵌二进制或测试来源，Human SHALL 可显式重试

#### Scenario: 显式安装后重新启动 Service

- **WHEN** Human 完成所需 Tilt 的显式安装，先前的 Service 启动请求曾因缺失返回未就绪
- **THEN** Host SHALL 刷新安装事实，并允许 Human 显式重试原启动请求
- **AND** 安装完成 SHALL NOT 自动重放此前的启动请求，也 SHALL NOT 直接证明 Service 已就绪
