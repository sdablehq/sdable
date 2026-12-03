## ADDED Requirements

### Requirement: 共享存储失效保留同一故障身份

项目句柄 owner SHALL 在关闭或 panic 退役时生成一次带项目和退役原因的结构化错误；后续失败读取 SHALL 传播同一 errorId，不由调用层按字符串重新分类。独立句柄或重新打开后的新故障 SHALL 保留独立身份。无法取得的原始 panic 因果关联 SHALL 不得伪造。

#### Scenario: 同一关闭句柄经多个边界传播

- **WHEN** 多个 Session 与命令观察同一个已关闭句柄
- **THEN** 它们保留同一源错误身份与各自上下文，统一呈现不生成多条独立故障

#### Scenario: 独立关闭与新生命周期

- **WHEN** 另一个句柄关闭或重新打开的句柄发生新故障
- **THEN** 新故障有独立身份，不能仅因文字相同被吞并
