## ADDED Requirements

### Requirement: 外部工作流按已声明的文件集提交方案

Project SHALL 通过 documents.files 接收外部工作流的完整材料。每项包含 Change 内相对路径 path 和原文 content；创建、编辑按具体工作流声明的产物路径和必需项校验，登记版本保存整组原文。

#### Scenario: 提交外部工作流的自定义产物

- **WHEN** 外部工作流声明必需的 review.md 并省略 design，Agent 一次提交其完整文件集
- **THEN** 工具 SHALL 接收该版本，允许按原路径回读 review.md；省略 design 符合该工作流的材料契约。

#### Scenario: 文件集不符合声明

- **WHEN** 提交缺少必需文件，或含重复路径、越出 Change 的路径或工作流未声明的路径
- **THEN** 原调用 SHALL 指出具体路径或缺失的产物规则；上个已登记版本继续可读。

#### Scenario: 切换两个外部工作流

- **WHEN** 项目从外部 A 切到外部 B，两者公开的工具定义相同
- **THEN** 工具 SHALL 保持 files 入参；新的编写指引与校验依据来自 B。外部 A 的旧 Plan 仍按原版可读，编辑按精确身份返回失配结果。

#### Scenario: 从外部材料取得工作要求

- **WHEN** 外部方案包含普通产物或兼容 OpenSpec 的原生行为差量
- **THEN** 方案域 SHALL 只从该工作流声明的 specs 产物中，由原生 delta 读取成功的变更派生 R；只有普通文件时产生零个 OpenSpec R，适用 delta 无效时返回解析诊断。
