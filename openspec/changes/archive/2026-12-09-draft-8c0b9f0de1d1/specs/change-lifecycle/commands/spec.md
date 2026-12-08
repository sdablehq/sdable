## REMOVED Requirements

### Requirement: 创建的 Change 和其命令可唯一回读
**Reason**: 创建身份与命令重放统一归入下述要求。
**Migration**: 已有 Change、Workspace 和命令回执沿用原身份。

## ADDED Requirements

### Requirement: Draft 按创建命令分配身份

Authority SHALL 为每个首次受理的独立创建命令分配一个 Draft。命令、Change、创建事件和回执在同一项目事务内提交。新 Change 与 Workspace 共用十二位小写十六进制后缀；已有对象沿用原身份。

#### Scenario: 重放创建命令
- **WHEN** 客户端再次提交已受理的创建命令
- **THEN** 相同输入返回原结果，输入冲突时拒绝。

#### Scenario: 分配冲突或提交失败
- **WHEN** 候选身份已使用或已受清理回执保护
- **THEN** 有界重试；耗尽或事务提交失败时保留先前对象，新的身份、子记录和成功回执均不生效，允许重试。

#### Scenario: 从 Cancelled 显式创建独立 Draft
- **WHEN** Human 从已完成业务清理的 Cancelled 方案显式创建新草稿
- **THEN** 以原 Project、来源 Change、呈现 revision 和命令受理，分配独立身份及创建时间，保持来源原样；同命令同输入重放原草稿，不同命令可从同一版本分别创建。Done 保持只读，拒绝从它创建后继。

#### Scenario: 从三种来源建立草稿
- **WHEN** Human 接纳 Plan 的所见版本、提交手工表单或从 Cancelled 的所见 revision 创建
- **THEN** 各入口核对来源、项目、合法字段和 Git 依据，以创建回执定位 Draft。只有描述的草稿也可创建；仅表单入口保存本次选择的配置。
