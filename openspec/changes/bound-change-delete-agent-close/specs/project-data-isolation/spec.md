## ADDED Requirements

### Requirement: Change 删除接纳与所属材料写入按提交顺序隔离

Host SHALL 从实际写入目标确定所属 Project 和 Change。修改已存在 Change 或其材料的普通业务写入 SHALL 在持有项目写事务时确认目标仍存在、未进入 Cancelled 且没有未完成的删除请求，并在同一事务中提交全部效果。MCP、桌面命令和后台回调 SHALL 服从同一规则。删除接纳点 SHALL 是清理请求的提交。仅删除 owner 可凭已登记请求执行匹配的清理步骤。

#### Scenario: 删除接纳与业务写入交错

- **WHEN** Reviewer 或其他工作已启动，结果写入和删除请求先后取得项目写事务
- **THEN** 先提交的业务结果 SHALL 纳入随后的清理；删除先提交时，迟到的整个业务写入 SHALL 被拒绝，不追加证据、消息、任务或回执
- **AND** 此拒绝 SHALL NOT 将删除请求改为失败，同项目其他 Change 的写入资格 SHALL 保持独立

#### Scenario: 清理中断和最终状态

- **WHEN** 已接纳的清理失败待重试、Delete 已进入 Cancelled 或 Remove 已移除 Change
- **THEN** 普通写入 SHALL 持续受阻，旧请求 SHALL NOT 重建所属材料
- **AND** 清理 owner SHALL 依据原请求与当前步骤恢复，实际持有库外可写资源的 owner SHALL 在资源边界阻止已失去归属的写入
