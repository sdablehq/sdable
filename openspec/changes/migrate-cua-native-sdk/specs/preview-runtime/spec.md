## MODIFIED Requirements

### Requirement: 原生控制仅使用宿主拥有的 Cua

Host SHALL 直接启动固定版本的 embedded Cua runtime，Bundle SHALL 使用同版本官方 CUA 原生 SDK 显式连接 Host 提供的私有 endpoint 执行窗口操作；不得自行实现 CUA MCP 或 daemon 协议，不得启动或发现另一个 runtime。Bundle SHALL 校验驱动报告的实际宿主身份和权限，使用已绑定的 PID、窗口及进程代次。旧 Swift 输入驱动、可配置可执行路径与旧运行记录 SHALL 失效，不兼容读取或回退。

#### Scenario: 原生输入使用唯一新驱动
- **WHEN** 有效控制会话请求原生观察或动作
- **THEN** Bundle SHALL 仅调用 Host 拥有的 Cua，动作前重新验证目标，原生动作返回完整结果，Agent 显式调用原生观察取得真实图像
- **AND** 旧运行记录 SHALL 明确要求重启 Preview，不执行旧驱动

#### Scenario: Cua 运行失败后释放并重新观察
- **WHEN** Cua 超时、退出或传输失败
- **THEN** Host SHALL 回收本次运行，输入 SHALL 不重放，旧观察 SHALL 失效
- **AND** 后续输入 SHALL 要求重新截图；共享桌面操作仍须互斥

#### Scenario: Cua 前台动作归还焦点
- **WHEN** 有效租约显式请求 foreground 输入
- **THEN** Cua SHALL 在该动作内临时使用前台并恢复原焦点，不让 Bundle 维持第二套焦点驱动
- **AND** 投递被拒绝、目标失效或传输失败 SHALL 明确失败，不以后台或旧实现重试

#### Scenario: 未确认动作通过新观察判断效果
- **WHEN** Cua 接受动作但返回 unverifiable，未报告投递失败
- **THEN** 系统 SHALL 将完整上游动作结果返回 Agent，保留当前有效连接并允许显式观察
- **AND** Agent SHALL 根据新观察判断下一步，不把 accepted 或 confirmed 等同于任务完成，不盲目重放动作

#### Scenario: Agent 工具与实际驱动能力一致
- **WHEN** Agent 连接原生 Preview
- **THEN** 工具 SHALL 准确描述实际焦点恢复、截图坐标与失败恢复语义，并提供固定版本的原生 Cua 工具 schema；不保留旧自有输入动作别名
- **AND** 完成能力验收 SHALL 包含真实 Agent 经受控工具链操作实际 Preview 并检查应用状态

#### Scenario: 快捷键指向已观察的输入位置
- **WHEN** Agent 调用原生按键工具并显式提供其支持的窗口内坐标
- **THEN** Bundle SHALL 校验运行目标，Cua SHALL 按原生 schema 校验观察引用和坐标并执行聚焦及按键投递
- **AND** 未提供位置时 SHALL 保留当前输入目标，不猜测或点击默认位置

#### Scenario: 嵌套原生对话框保持实例归属
- **WHEN** 已绑定窗口打开目录选择框及其子对话框
- **THEN** Bundle SHALL 依据该进程的真实 AX 层级选择最内层可操作对话框，截图与输入仍绑定其精确窗口
- **AND** 子对话框关闭后 SHALL 重新观察父对话框；不能证明父子关系的多个候选仍须明确拒绝

#### Scenario: 原生控制连接保留驱动会话
- **WHEN** 同一有效 Preview 租约连续观察和操作同一运行实例
- **THEN** Host SHALL 保持同一 Cua runtime 及官方 SDK 连接所拥有的驱动会话，允许使用该会话最近观察产生的 AX 元素引用
- **AND** 断开、租约结束、运行代次变化或传输失败 SHALL 清理会话及子进程，旧元素引用不得跨新连接继续使用
- **AND** Agent SHALL 通过原生观察获得窗口截图、可用 AX 元素与上游拒绝或升级信号，在所属实例内选择下一步操作

#### Scenario: 原生观察保留静态结果文本
- **WHEN** 原生窗口同时包含可操作控件和不可操作的状态或结果文本
- **THEN** 连接观察必须包含同一窗口的截图、可操作元素与完整 AX 文本；后续原生观察保留上游完整结果，应用菜单仍受同一应用权限上限约束
- **AND** 不得将可操作元素数组缺项解释为结果不存在，未确认 effect 必须根据新观察判断而非自动重放


## ADDED Requirements

### Requirement: 原生 SDK 随 Tauri Bundle 完整交付

Tauri Bundle SHALL 固定并交付与 Cua driver 一致的官方原生 SDK 及当前受支持平台的运行依赖，通过官方 SDK 的公开接口连接 Host runtime。分发产物 SHALL 不依赖源码 checkout 或全局安装；缺失或不兼容的 SDK SHALL 明确失败，不回退旧 MCP adapter、自造协议或其他 runtime。

#### Scenario: 独立分发使用同版本原生 SDK
- **WHEN** Tauri Bundle 被放到不含源码 checkout 及其 node_modules 的独立目录
- **THEN** Bundle SHALL 加载随包交付的官方 SDK 与对应平台的原生库，并连接 Host 提供的私有 endpoint
- **AND** 运行依赖、许可证与原生签名 SHALL 纳入既有 Bundle 分发流程

#### Scenario: SDK 缺失或不兼容时拒绝接入
- **WHEN** SDK、平台原生库或 Host driver 缺失、不兼容，或未提供 Host 私有 endpoint
- **THEN** 连接 SHALL 明确失败并保留诊断，不执行原生输入，不寻找默认 daemon 或旧 MCP 入口
