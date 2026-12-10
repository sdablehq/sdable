## REMOVED Requirements

### Requirement: 原生历史按请求范围读取

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 公共场景移至「原生历史按绑定与请求范围返回」，专有场景归 provider-codex。迁移对应 Scenario 的 coverage 和现有用例。

### Requirement: Agent-owned input replay is bound to accepted Core facts

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 公共场景移至「回放的用户输入绑定 Core 已接纳提交」，专有场景归 provider-cursor。迁移对应 Scenario 的 coverage 和现有用例。

## ADDED Requirements

### Requirement: 原生历史按绑定与请求范围返回

对已验证支持原生分页的 Provider，系统 SHALL 将首次窗口、补页与指定 Turn 的阅读范围传递到原生读取边界，保留原游标及所属身份；SHALL NOT 为返回一个有界页面先聚合全会话正文后再切片。Provider 缺少对应能力时 SHALL 明确限制，不广告或伪造支持，也不静默退回全会话加载。缓存与虚拟窗口 SHALL 只承担有界展示和既有读取复用。

#### Scenario: 未接通的 Provider 不建立兼容回退

- **WHEN** Provider 未声明或未通过某原生历史读取能力验证
- **THEN** 系统 SHALL 报告该读取能力的实际边界，不使用旧全量回放或本地 Transcript 旁路补齐
- **AND** 适用的普通流式执行、独立治理材料和已保存 Human 决定 SHALL 不因该读取限制被重新解释

#### Scenario: 连接只能整段回放

- **WHEN** 请求原生分页或指定 Turn，连接只能完整读取
- **THEN** 系统 SHALL 报告该范围不可用；完整读取保留独立入口。

### Requirement: 回放的用户输入绑定 Core 已接纳提交

Host SHALL 展示原 Provider 返回的内容，凭确切的原生提交关联恢复 Core 来源和类型。普通历史仅作展示投影，读取不触发派发或治理状态变更。

#### Scenario: Framed input survives restart and chunked replay
- **WHEN** Host 重启，Provider 将历史用户内容拆分或合并
- **THEN** Host SHALL 按原生边界显示返回内容；新输入的 Sdable 补充不进入用户气泡。

#### Scenario: User text contains transport-looking content
- **WHEN** 用户输入 JSON、Unicode、首尾空白或形似帧头的文字
- **THEN** Host SHALL 原样发送并展示 Provider 返回的用户文字。

#### Scenario: Multiple Sessions or consecutive inputs are replayed
- **WHEN** 不同 Session 或同一 Session 的同文提交被读取
- **THEN** Host SHALL 只将确切原生提交关联到对应 Core 锚点；无关联时按普通消息读，真实身份冲突沿既有诊断处理。

#### Scenario: Old and framed inputs are adjacent without an assistant reply
- **WHEN** 相邻的旧记录和新消息之间没有助手回复
- **THEN** Host SHALL 按实际协议边界归组并展示两者的返回内容。

#### Scenario: A predefined or image-only input is replayed
- **WHEN** 已关联输入具有预设标题或只有图片
- **THEN** Host SHALL 保留已核对的来源、预设标题及同次实际返回的图片。

#### Scenario: 格式与隐藏上下文变化不阻断阅读
- **WHEN** 显示历史时当前语言、上下文或旧文本序列化形式不同
- **THEN** Host SHALL 展示实际返回内容，既有 Core 提交指纹保持有效。
