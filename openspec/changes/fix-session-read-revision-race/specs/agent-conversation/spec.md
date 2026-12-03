## ADDED Requirements

### Requirement: 已读位置在并发会话更新下单调合并

Human 查看会话后，系统 SHALL 由 Core 在该 Session 的最新状态上确认实际读取的治理序号。已读位置 SHALL 只向前推进，SHALL NOT 因无关 Session revision 前进而拒绝。请求 SHALL 只确认已返回给调用方的读取范围，SHALL NOT 自动扩展到提交时的最新内容。Session 身份、合法读取范围及既有命令指纹与回执约束 SHALL 保持有效；读取位置与命令回执 SHALL 在既有原子提交边界内持久化。

#### Scenario: 打开会话期间后台更新推进版本

- **WHEN** Human 打开已有会话，历史读取后 Provider 连接或会话配置更新已使 Session revision 前进
- **THEN** Core SHALL 接纳该 Session 中合法读取位置的确认，而不报告会话版本过期
- **AND** 已成立的 Provider 身份、连接状态和模型选择 SHALL 保留

#### Scenario: 读取后新增内容仍未读

- **WHEN** 已返回的读取范围之后又追加内容，然后原读取确认到达
- **THEN** Core SHALL 只将请求范围及之前内容标为已读
- **AND** 后来追加的内容 SHALL 继续由未读状态投影呈现

#### Scenario: 并发读取请求乱序到达

- **WHEN** 多个读取确认携带相同旧 Session revision，以更靠后、更靠前、重复或空读取位置的顺序到达
- **THEN** Core SHALL 保留最靠后的已成立读取位置，不因前一次读取推进 revision 而拒绝
- **AND** 未推进读取位置的请求 SHALL NOT 再增加 Session revision

#### Scenario: 非法读取请求保留状态和错误身份

- **WHEN** 请求引用不存在的 Session、超出已有治理序号，或以相同 command ID 改变原请求
- **THEN** Core SHALL 返回对应的 Session 身份、读取越界或命令载荷冲突错误
- **AND** 已成立的读取位置、会话事实和命令回执 SHALL 保持不变

#### Scenario: 已读提交失败后重试和重启

- **WHEN** 已读位置和回执提交失败，随后重试成功并重新打开存储
- **THEN** 失败 SHALL 不留下部分已读位置或回执，重试 SHALL 能原子提交两者
- **AND** 重启后同一命令的相同载荷 SHALL 返回原回执，不倒退后续已经成立的读取位置
