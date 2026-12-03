## ADDED Requirements

### Requirement: 方案业务状态不构成应用关闭责任

App 和 Project 关闭 SHALL 沿既有生命周期边界停止接纳提交并收束实际工作。方案展示关联、未完成或未通过的文档、未确认候选及无实际资源的历史执行记录 SHALL 不作为关闭门禁。Host SHALL 仍核验或按原合约交接拥有的实际资源，收束已接纳的 Human 保存责任，并保留真实失败。

#### Scenario: 失败与未确认方案不阻塞关闭

- **WHEN** Session 有未通过或未确认方案的关联，且没有相关运行资源或待提交的已接纳保存
- **THEN** Project 和 App SHALL 正常关闭，重开后已登记版本 SHALL 仍可读取

#### Scenario: 实际资源或确认保存待收尾

- **WHEN** 关闭时仍有在用的验证资源或已接纳的 Human 保存
- **THEN** 原 owner SHALL 停止接纳并核验、结算或按既有合约交接实际责任，不将未确认状态报告成已完成
