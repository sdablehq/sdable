## MODIFIED Requirements

### Requirement: Preview 作为可用性已知的可选工具

系统 SHALL 由同一 Host runtime owner/factory 向 worker、reviewer 与状态接口提供三层事实：Project 配置、当前 Attempt 选择及当下已观察的启动/连接/可观测性。Attempt 选择 SHALL 优先来自现有 RuntimeBasis；尚无 Basis 时只可从既有 Change 选择投影“已解析但未冻结”的事实，不把 Project catalog 冒充 Attempt 选择。动态运行状态 SHALL 不改写冻结选择；Human 明确再次运行采纳新基础时，当前环境 SHALL 跟随该已提交基础，具体采纳边界由 configure-services-for-next-run 规定。

本轮 Review SHALL 保存派发时使用的环境上下文；历史回读不以当前环境回填。读取 SHALL 复用既有 RuntimeStore、Binding 和 Browser view buffer，不另起探测或服务、不让 Agent 填写环境身份。未知、未运行、不可用及已有诊断 SHALL 保持区别。能力和启停变化不成为新的复核材料失效条件。

Preview 不可用、未知或未选择 SHALL 不自动形成 Human blocker，也不默认要求 Human 恢复 Tauri。worker MAY 在现有 Workspace 与权限内自主启动进程、运行可行验证并提交真实观察；这些行为不得冒充 managed Preview 或 native 已验证。reviewer 按冻结承诺判断观察，不因工具偏好单独拒绝；确缺观察时保留 R 具体否定和限制，不包装成代码缺陷。真正需要 Human 独占决策、权限或信息时才沿既有 attention 处理。

#### Scenario: 存在可用 Preview

- **WHEN** 当前 Attempt 绑定具备 Preview 资格且当前可观察的 Service
- **THEN** 三个消费者 SHALL 使用同源事实，建议worker生成真实观察；建议不成为全局Ready门禁

#### Scenario: 没有可用 Preview

- **WHEN** 当前 Attempt 没有可用 Preview
- **THEN** 系统 SHALL 提供所属层级的已知原因；worker可执行其他可行验证，不自动阻塞Approve & Run或Ready
- **AND** 不默认请求Human恢复Tauri，其他观察的充分性仍按具体R判断

#### Scenario: 没有运行实例或能力尚未知

- **WHEN** 没有运行实例或既有事实尚不确定
- **THEN** 系统 SHALL 区分未运行、未知和已知不可用，不从空列表推断Project没有能力，也不新增探测
- **AND** Web Service ready但Browser无当前frame时保留Unknown；owner已有页面、协议或连接故障时保留Unavailable及原诊断

#### Scenario: 替代观察不足以证明实际承诺

- **WHEN** 无Preview且替代材料仅证明局部逻辑，未覆盖所承诺的真实原生行为
- **THEN** reviewer SHALL 将该R正式判为未通过，理由说明尚缺观察与可行最小验证方向
- **AND** 环境限制不使R通过，也不单独使代码未通过或形成Human blocker

#### Scenario: 阅读历史复核时环境已变化

- **WHEN** Review完成后环境或运行状态变化，再读取原结果
- **THEN** 系统 SHALL 使用当轮保存事实，缺失保持未知；当前环境不回填历史
- **AND** 复核材料适用性仍按原语义输入检查，不因Preview启停自动撤销或授予通过

#### Scenario: Project 有服务但 Attempt 显式为空

- **WHEN** Project配置Tauri或Web，而本Attempt冻结选择为空
- **THEN** worker、reviewer和status SHALL 一致表达Project有配置、Attempt未选择服务、当前无该Attempt受管Preview
- **AND** 不宣称Attempt已配置Tauri，不把空选择投成需要Human恢复的环境故障

#### Scenario: 选择固定而运行状态动态更新

- **WHEN** 同一冻结选择从ready变为stopped、failed再恢复
- **THEN** 三个消费者 SHALL 读取当下状态与原诊断，保持选择及历史Capture不变
- **AND** 新一轮Review保存新上下文，旧Review保持原上下文

#### Scenario: 尚未冻结时只说明已解析选择

- **WHEN** Attempt尚无RuntimeBasis，而Change已有明确空或非空选择
- **THEN** factory SHALL 分开投影配置、已解析选择和缺少冻结事实，不用全Project服务替代选择
- **AND** 作用域不匹配或读取失败保持Unknown及所属诊断，不启动服务或补造Basis

#### Scenario: 自主可行验证与 Human 独占输入

- **WHEN** worker可在现有授权环境执行进程验证，或下一步确需Human独占权限、决策或信息
- **THEN** 前者 SHALL 自主完成可行验证并如实记录来源与限制；后者才提交具体Human blocker
- **AND** 缺少Preview、缺少截图、尚未验证的R或普通剩余工作本身不得成为Human blocker
