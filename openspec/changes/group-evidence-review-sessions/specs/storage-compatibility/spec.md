## ADDED Requirements

### Requirement: 复核来源链使用明确的 Project 布局转换

统一 Project 数据库 SHALL 通过相邻 layout 3→4 转换，为 ReadyRequest 增加实际请求来源字段，为 EvidenceReview 增加 Ready 请求引用。历史来源 SHALL 按其原始格式精确识别；没有权威请求来源的旧记录 SHALL 显式保存未知，不推断关联。Session schema、委派关系和其他业务 payload SHALL 保留，历史步骤身份与审计字段 SHALL 不改变。

#### Scenario: 旧请求和复核转换后保持可读
- **WHEN** 精确识别的 layout 3 包含旧 Ready 请求和复核记录
- **THEN** 转换 SHALL 原子补入 requesterSessionId:null 与 readyRequestId:null 并提交 layout 4
- **AND** 原 verdict、failure、输入、请求状态、Session 和其他业务内容 SHALL 保持，重新打开和第二次启动 SHALL 不重复转换或猜配

#### Scenario: 转换失败不留下部分版本
- **WHEN** 来源格式未知、字段冲突或转换写入失败
- **THEN** 转换 SHALL 拒绝或回滚，保留原 payload、版本与已有备份
- **AND** 重试 SHALL 从最近已提交版本继续；旧相邻转换 SHALL 仍产出其真实历史目标
