## REMOVED Requirements

### Requirement: 原生临时交互复用原请求响应边界

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 公共场景移至「临时交互只回应仍有效的原请求」，专有场景归 provider-codex。迁移对应 Scenario 的 coverage 和现有用例。

## ADDED Requirements

### Requirement: 临时交互只回应仍有效的原请求

原生临时交互 SHALL 经实际协商能力和原请求身份一次性回应，不另建持久用户消息作为替代。

#### Scenario: 原生问答与持久治理请求有不同生命周期

- **WHEN** 原生临时请求结束，或一个独立的 Sdable 持久问题跨 Turn 等待处理
- **THEN** Host SHALL 在原生临时请求结束时按原执行身份结算；独立持久问题保留原身份及待处理状态，不能随原生请求或 Turn 结束被清除。

#### Scenario: 在原生请求有效时回答表单

- **WHEN** 有已协商的表单和有效原请求
- **THEN** Host SHALL 按原 schema 校验，向原请求回应一次；迟到的回答保留过期结果。
