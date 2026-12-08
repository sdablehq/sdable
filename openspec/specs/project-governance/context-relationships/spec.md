# project-governance/context-relationships Specification

## Purpose

项目治理按 Change 固定的治理模型校验一级 Context 声明及其跨域约定，解释材料归属，并区分正式工作流、开发期旧绑定与已不可用的执行入口。

## Requirements

### Requirement: 项目可显式选择随应用提供的局部声明工作流

Sdable SHALL 仅以正式 `sdable-schema-v1` 和匹配的治理模型交付受管 Sdable 局部声明工作流。项目显式选用后，新 Change 固定实际包身份，按各域局部声明读取归属及跨域关系。正式构建、项目选择和运行入口只提供正式 Sdable 工作流。

#### Scenario: 项目启用正式工作流

- **WHEN** Human 在仅安装正式治理包的环境中为具有有效局部声明的项目选择 Sdable 工作流并创建 Change
- **THEN** 新 Change SHALL 固定正式工作流的 schema 名、版本、模板树摘要及模型身份和摘要，并可读取已有的 Context 归属和跨域约定

#### Scenario: 候选引用不存在的对端

- **WHEN** 局部声明引用该候选材料中不存在的 Context
- **THEN** 治理校验 SHALL 指出声明方和对端，阻止以该材料发布

#### Scenario: 项目启用包内旧版本

- **WHEN** 原来启用了包内旧版本的项目在仅安装正式包的环境中请求按该旧版本创建 Change
- **THEN** 系统 SHALL 报告该工作流已不可用并保留项目配置；Human 可显式选择正式工作流，后续创建按正式包身份固定

#### Scenario: 其他项目和旧 Change 继续打开

- **WHEN** 应用切换后重新打开其他项目，或查阅已收口的开发期 Change（包括固定旧版本的 Change）
- **THEN** 项目已有选择 SHALL 可读，旧 Change 的原归档和固定身份可在内部 Git 按原提交查阅

#### Scenario: 使用开发期配置或绑定执行操作

- **WHEN** 项目或 Change 请求在正式环境中使用已退役的工作流、旧绑定命令或开发期固定摘要执行治理操作
- **THEN** 正式环境 SHALL 无法经这些入口执行旧工作流；对需解析旧身份的请求保留原材料并报告失败，包括开发期旧版本与正式版本同名而摘要不同的绑定

### Requirement: 仅安装正式治理包即可完成新 Change 的归档及恢复

正式工作流 SHALL 提供新 Change 从创建、Human 确认 Definition 到 Human Accept 后归档所需的全部 Sdable 治理材料，且归档中断后可按原操作继续。

Ready 校验、Accept 预检及归档恢复 SHALL 依据 Change 固定的 schema 读取材料。

#### Scenario: 仅安装正式包时确认并归档

- **WHEN** 项目仅安装正式工作流，创建新 Change，Human 确认 Definition，并在满足既有条件后执行 Accept
- **THEN** 该 Change SHALL 按其固定身份完成归档，归档结果可回读

#### Scenario: 正式工作流归档中断后恢复

- **WHEN** 上述 Change 的归档已经开始并在完成前中断，随后在仍仅有正式工作流的环境中恢复原操作
- **THEN** 系统 SHALL 使用原决定、原操作及固定的治理材料完成同一归档，已提交结果只生效一次

#### Scenario: 切换设置后继续验收与恢复

- **WHEN** 项目切换默认工作流后，已固定 Sdable 的 Change 进行校验或恢复归档
- **THEN** Host SHALL 继续按原绑定核对声明和对端，缺少对端时指出双方；中断后沿原操作续办。
