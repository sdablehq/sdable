## MODIFIED Requirements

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
