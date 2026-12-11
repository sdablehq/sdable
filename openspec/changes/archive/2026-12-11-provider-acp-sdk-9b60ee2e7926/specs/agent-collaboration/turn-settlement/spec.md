## REMOVED Requirements

### Requirement: ACP Turn 执行与取消结算使用不同期限语义
**Reason**: 执行及取消期限由 Host 统一结算。
**Migration**: 原场景并入「普通 Turn 执行与取消结算使用不同期限语义」。

## ADDED Requirements

### Requirement: 普通 Turn 执行与取消结算使用不同期限语义

Host SHALL 等待普通 Turn 的 Provider terminal response、传输失败或显式取消，SHALL NOT 以固定累计时长或无输出时长推断 Turn 失败。首次成功发送取消请求后 SHALL 按单调时钟最多等待 30 秒结算，后续输出与重复取消 SHALL NOT 续期。该边界 SHALL NOT 改写连接启动、权限请求、MCP 请求、ImplementChange 整体执行预算或治理目标终态协调的既有期限。

#### Scenario: 正常活动跨越原累计期限

- **WHEN** Agent 在同一 Turn 中持续执行且累计时间超过 30 分钟
- **THEN** Host SHALL 继续接收并按 Provider terminal response 结算，SHALL NOT 因累计时长判定 Turn 超时
- **AND** 文本、推理、Plan、工具与控制更新 SHALL 沿用既有分类和投影

#### Scenario: 静默长工具仍在等待结果

- **WHEN** 未取消的 Turn 正等待工具或 Provider 结果且暂时没有任何更新
- **THEN** Host SHALL 保持请求等待，SHALL NOT 仅以无输出时长认定执行失败
- **AND** Human SHALL 仍可停止当前 Turn，传输断开 SHALL 仍沿用 Unknown 结算

#### Scenario: Stop 后 Provider 确认终态

- **WHEN** Host 发送当前 Turn 的取消请求且 Provider 在 30 秒内返回 terminal response
- **THEN** Host SHALL 使用既有终态结算路径，保留部分内容且不重复派发取消

#### Scenario: Stop 后 Provider 未确认终态

- **WHEN** 取消请求写入失败，或发送后经过 30 秒仍未收到 Provider terminal response
- **THEN** Host SHALL 返回明确诊断并沿用 Unknown 结算，SHALL NOT 将取消请求伪装为 Provider 已停止
- **AND** 持续更新或重复 Stop SHALL NOT 延长期限，SHALL NOT 关闭其他 Session 共用的运行资源

#### Scenario: 结果未知后显式恢复

- **WHEN** Turn 结果未知，Human 显式恢复 Session 并发送后续请求
- **THEN** Host SHALL 通过既有恢复路径接纳新 Turn，旧 Unknown 和部分内容 SHALL 保留
- **AND** 旧请求 SHALL NOT 自动重放，正常新 Turn SHALL NOT 继承旧取消期限