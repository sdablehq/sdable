# service-runtime/capture Specification

## Purpose

定义 Preview Capture 的原始观察、运行身份、持久原件和可关联的要求。Host 交付带来源的观察材料，由证据域决定能否作为本次验收依据。

## Requirements

### Requirement: Preview 观察结果不改变生命周期

系统 SHALL 将 Preview Capture 视为观察材料，其接纳和适用性与生命周期转换及 Human Accept 保持独立。

#### Scenario: Human 捕获 Preview

- **WHEN** Human 捕获当前 Preview
- **THEN** 该 Capture MAY 通过 Evidence 边界被接纳为 Evidence
- **AND** 仅凭该 Capture SHALL NOT 改变 Change Stage 或记录 Human Accept

### Requirement: Preview 的截图和操作结果标明实际观察对象

截图 MUST 标明实际观察对象；工具成功返回不得代替应用状态变化的验证。

#### Scenario: 原生观察明确坐标基准

- **WHEN** Provider 返回原生窗口或弹窗的 Computer 观察
- **THEN** Host 向 Agent 透出该原始截图的像素宽高，并明确指针坐标相对于原图左上角
- **AND** 图片展示缩放不改变输入坐标基准；宽高由 Provider 观察推导，不要求 Agent 填写

#### Scenario: 原生捕捉内部失败

- **WHEN** ScreenCaptureKit 返回内部捕捉错误而非用户拒绝权限
- **THEN** 工具保留原始错误，不将其归因为缺少屏幕录制权限
- **AND** 隐藏窗口的失败提示可以通过已授权的显式前台观察恢复；错误本身不触发显示或重试

### Requirement: 原生 Capture 保留目标身份与按需诊断

受管 Tauri Capture MUST 保留实际截图窗口 ID、进程 PID 与启动时间、监督进程启动身份、运行实例和可执行文件路径。采集前后进程身份或归属变化 MUST 拒绝发布混合代次原件。历史未知身份不得追填。

应用内 Webview 全屏状态、identifier 与数据目录 MUST 仅按需读取，并与实际截图目标分开表达。诊断失败 MUST 明确保留错误与未知状态，不得丢弃已通过目标身份校验的真实截图，也不得推断 false。Webview 状态不得冒充原生弹窗状态。采集不改变窗口状态，不构成 Requirement 满足或 Human Accept。

#### Scenario: 采集时运行身份随原件传递

- **WHEN** 当前进程属于受管进程组且采集前后启动身份一致
- **THEN** Capture 保存实际窗口 ID 与进程启动身份并随原件进入 Evidence

#### Scenario: 采集途中代次变化或身份读取失败

- **WHEN** 应用或监督进程代次变化或进程归属无法核实
- **THEN** Capture 拒绝发布混合代次事实，稳定的新采集可恢复

#### Scenario: 采集原生全屏状态

- **WHEN** 调用者按需请求应用内窗口诊断
- **THEN** Capture 独立保存 Webview 标签、全屏状态和采样时间，实际截图目标另行保存

#### Scenario: 原生状态读取失败

- **WHEN** 可选应用内接口拒绝读取或返回无效状态
- **THEN** 已校验目标的截图仍可注册，诊断错误明确返回且缺失状态保持未知

### Requirement: 临时观察与日志资源有界

Provider MUST 对持续日志写入与读取设置容量上限。Computer 临时观察 MUST 仅在其拥有的临时目录内保留近期有限图片，不得清理注册 Capture 或 Evidence 内容资源。已提交原件由 Evidence 独立保留。

#### Scenario: 长时间操作后保留正式材料

- **WHEN** 日志或临时观察超过保留上限
- **THEN** 系统回收旧临时内容，保留近期诊断与当前观察，已注册和已提交材料仍可读取

### Requirement: Capture 要求列表保持数组契约

Core SHALL 在 Preview Capture 序列化输出中始终提供 requirementKeys 数组，包括未关联要求的观察材料。该输出 SHALL NOT 推断 Evidence admission 或改变生命周期。

#### Scenario: 未关联要求的 Capture 输出

- **WHEN** Capture 没有关联要求，包括读取既有未包含该字段的记录后
- **THEN** Core SHALL 输出 requirementKeys 为 []，供界面安全投影未关联状态

#### Scenario: 已关联要求的 Capture 输出

- **WHEN** Capture 具有关联要求
- **THEN** Core SHALL 完整保留 requirementKeys 的内容及顺序

### Requirement: 发布原件前核对实际采集基础

Host SHALL 为同一 Capture 关联采集基础、图像摘要和受管目标，并按同一规则为界面和 Agent 登记原始观察。

#### Scenario: 采集期间材料变化

- **WHEN** 采集前后验证材料或运行代次不同
- **THEN** Host SHALL 拒绝登记该原件，保留其他运行事实，要求在稳定基础上重新采集。

#### Scenario: UI 与 Agent 共享 Capture 注册规则

- **WHEN** Human 或 Agent 取得当前受管目标的截图
- **THEN** Host SHALL 保存采集依据和图片摘要，可按 Capture ID 将观察材料送交独立的 Evidence admission。

### Requirement: 按 Capture 身份提供原件

Host SHALL 按已登记的 Capture 身份读取原件。删除和读取失败须归于各自原件及操作；界面消费相应结果。

#### Scenario: 已保存原件读取失败

- **WHEN** 所选 Capture 的原件读取发生 I/O 错误
- **THEN** Host SHALL 返回对应 Capture 的真实失败，其他原件和已经提交的删除结果分别保留。
