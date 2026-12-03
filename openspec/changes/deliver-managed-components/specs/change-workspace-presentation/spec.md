## ADDED Requirements

### Requirement: Change 的启动区域只呈现服务目标与关联

Change 的启动区域 SHALL 只呈现服务目标是否存在以及服务目标与组件的关联是否完整。该区域 SHALL NOT 呈现基础组件的名称、安装状态或安装入口。

#### Scenario: 没有服务目标

- **WHEN** 当前 Change 或 Attempt 没有选定的服务目标
- **THEN** 该区域 SHALL 呈现缺少服务目标的原因与选择入口
- **AND** SHALL NOT 呈现任何组件安装入口

#### Scenario: 存在关联不完整的服务目标

- **WHEN** 存在选定的服务目标，但其中某个缺少组件引用
- **THEN** 该区域 SHALL 指明该服务目标及其缺失的关联
- **AND** SHALL 提供建立关联的入口，而不是组件安装入口

#### Scenario: 服务目标与关联齐备

- **WHEN** 服务目标与关联均完整
- **THEN** 该区域 SHALL 呈现可启动状态
- **AND** 基础组件是否已安装 SHALL NOT 改变该区域的呈现，也 SHALL NOT 在该区域形成错误
