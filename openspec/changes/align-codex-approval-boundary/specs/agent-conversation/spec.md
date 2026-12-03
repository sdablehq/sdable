## ADDED Requirements

### Requirement: 权限回答历史保留接纳语义且不能恢复授权

Core SHALL 复用既有 InteractionResponseFact 保存 Host 已验证的原 Permission 请求、Human 精确决定、来源与序列，先原子持久化再交付 Provider。该事实 SHALL 仅证明回答接纳，不单独证明交付或原生执行成功。新持久 payload 语义 SHALL 提升所属数据版本并通过已登记的连续相邻迁移转换。旧标题/action 回答 SHALL 由冻结来源定义精确识别，保留原 JSON、身份、序列和可用历史文本，仅作为不可执行历史读取；缺失 optionId 或授权范围 SHALL 保持未知，不反推或补默认允许。历史回放 SHALL 不创建或回答活权限请求。

#### Scenario: 保存并回读精确 Human 决定

- **WHEN** Human 对有效请求选择原生 optionId，Host 成功保存回答后即时展示或再次读取历史
- **THEN** 请求/决定及其原 Session/Turn、身份、顺序和已知范围 SHALL 一致且唯一
- **AND** 回包失败或执行未知 SHALL NOT 被历史展示为操作成功；已接纳事实不授予另一请求权限

#### Scenario: 升级旧标题与 action 记录

- **WHEN** 受支持来源包含旧 Permission title 与 accept/decline/cancel 记录
- **THEN** 相邻迁移 SHALL 保留原始事实并生成仅供历史读取的表示，范围未知且不能交付到新 Provider 请求
- **AND** 失败不部分提交；重启复用最近已提交版本，二次启动不重做转换；未知来源保持原件并报错

#### Scenario: Agent 回放历史权限内容

- **WHEN** 只读 Agent history/load 回放旧工具、审核记录或权限内容
- **THEN** Host SHALL 只投影可观察历史与已有 Human 回答
- **AND** SHALL NOT 登记活审批、发送允许或拒绝、创建新 Turn 或重放原操作
