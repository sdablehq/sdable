## ADDED Requirements

### Requirement: 目标分支变化后 Agent 能基于新材料重新准备方案或修订

Draft、Running 或 Ready Change 的当前 Turn 已成功准备一次修订时，显式发起的另一个准备请求 SHALL 按该 Change 的 destinationRef 独立绑定精确提交。若同一个目标引用解析到了不同提交且 Definition 业务依据未变，Host SHALL 在新请求实际完成准备后返回正常的工具结果，说明目标引用、原提交及本次提交，并要求 Agent 重新读取新准备的 Current Specs（涉及文档时）和基于本次材料重新生成修订。该结果 SHALL 提供本次已准备的指引。单纯的目标分支变化 SHALL NOT 上报 Agent 工具故障或要求另开 Turn。相同请求的重放 SHALL 保留自身已绑定的提交。真实 Git、隔离准备、持久化或并发失败 SHALL 继续由原责任边界报告。 Project Session 中，同一 Turn 对同一方案发起新的准备请求时，Host SHALL 以 Project HEAD 执行同样的比较；指引 SHALL 要求重新读取 Current Specs 并重拟方案。

#### Scenario: 同一 Turn 在目标分支变化后重新准备

- **GIVEN** 当前 Turn 已为一个 Change 成功准备修订
- **WHEN** 目标分支指向另一提交且业务依据未变，Agent 在同一 Turn 发起新的准备工具调用
- **THEN** Host SHALL 完成新提交的准备并返回含新旧提交与后续操作的正常结果
- **AND** Agent SHALL 能在同一 Turn 读取新准备的 Current Specs、重拟并登记基于新提交的修订，登记的提案仍须经过专用 Human 确认

#### Scenario: 分支变化后重放相同的准备请求

- **GIVEN** 准备请求已绑定精确提交
- **WHEN** 目标分支变化后重放同一个请求
- **THEN** Host SHALL 使用该请求的原提交，不以当前分支头替换它

#### Scenario: 同一 Turn 在 Project HEAD 变化后重新准备方案

- **GIVEN** 当前 Project Session 的 Turn 已为一个方案完成准备
- **WHEN** Project HEAD 指向另一提交，Agent 使用该方案发起新的准备请求
- **THEN** Host SHALL 完成新提交的准备，在正常工具结果中给出新旧提交，并告知 Agent 重新读取本次 Current Specs 和重新生成方案
- **AND** 重放原请求 SHALL 保留其原先绑定的提交
