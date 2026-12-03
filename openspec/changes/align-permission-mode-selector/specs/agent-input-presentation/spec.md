## MODIFIED Requirements

### Requirement: Composer permission selection targets the next Turn

系统 SHALL 在发送期间保留可操作的权限选择。权限控件 SHALL 复用 Agent 选择的无边框弹出表面，在触发器上方打开，展示当前受支持选择并支持指针、键盘和 Escape 关闭。权限选项 SHALL 只来自 Host 声明的当前 Agent 能力。每次提交 SHALL 通过既有 Agent input 和 Turn snapshot 捕获当前有效权限；后续选择 SHALL NOT 修改活动 Turn。

#### Scenario: Change permission during sending

- **WHEN** Human 在已提交 Turn 运行期间改变权限
- **THEN** 活动提交 SHALL 保留原权限
- **AND** 下一次提交 SHALL 使用新的有效权限

#### Scenario: Open and dismiss the shared permission selector

- **WHEN** Human 用指针或键盘打开 Composer 权限控件
- **THEN** 弹出菜单 SHALL 只展示当前 Agent 支持的权限并标记当前选择
- **AND** 选择支持项 SHALL 更新触发器并关闭菜单；Escape SHALL 关闭菜单且不改变选择

### Requirement: Composer projects Provider permission support

Composer SHALL 消费 Host 声明的权限能力，SHALL NOT 根据 Provider 名称分支或先构造全部模式再让 Human 排除不支持项。Adapter 能力仍为上限，实际 Session SHALL 继续协商原生可用性。权限状态拥有者 SHALL 从当前能力与 Human 偏好派生实际选择，界面、发送门禁和提交参数 SHALL 使用同一结果。偏好受支持时 SHALL 保留；不受支持时 SHALL 仅使用已声明支持的 requestApproval，SHALL NOT 自动提升到 fullAccess。没有受支持的安全选择时 SHALL 保持空选择并阻止提交，直至能力恢复或 Human 显式选择支持项。能力缺失 SHALL NOT 展示虚构选项。真实协商失败 SHALL 保留 Host 拒绝语义，SHALL NOT 通过 Renderer 降级重试。

#### Scenario: Initial selection follows Agent capabilities

- **WHEN** Human 首次打开某 Agent 的 Composer
- **THEN** 控件 SHALL 只展示该 Agent 支持的权限
- **AND** 默认偏好仅在受支持时 SHALL 成为实际选择，否则 SHALL 使用受支持的 requestApproval
- **AND** 发送 SHALL NOT 因 Composer 预先选中了不支持的模式而被阻止

#### Scenario: Switch to a Provider with fewer permission modes

- **WHEN** 当前权限偏好不受新 Provider 支持，而新 Provider 支持 requestApproval
- **THEN** Composer SHALL 隐去不支持项并展示选中的 requestApproval
- **AND** 下一次提交 SHALL 使用相同的 requestApproval，SHALL NOT 要求 Human 修正无效组合
- **AND** 仍受新 Provider 支持的 Human 选择 SHALL 保留

#### Scenario: Missing capabilities block submission without invented choices

- **WHEN** Host 尚未提供当前 Agent 权限能力或其能力为空
- **THEN** Composer SHALL 不展示虚构权限选项，鼠标和 Enter SHALL 不提交
- **AND** Session 提交入口 SHALL 不向 Host 发送空权限

#### Scenario: Permission capability recovery

- **WHEN** 当前权限能力由缺失恢复为可用
- **THEN** Composer SHALL 从当前能力重新派生选择并恢复相应提交能力
- **AND** 显示值与实际提交参数 SHALL 一致，已接纳 Turn 的权限 SHALL 保持不变

#### Scenario: Full access requires an explicit selection

- **WHEN** 当前 Agent 只声明 fullAccess，且 Human 未明确选择该模式
- **THEN** Composer SHALL 展示该选项但保持空选择并阻止提交
- **AND** 只有 Human 显式选择 fullAccess 后 SHALL 使用该模式提交
