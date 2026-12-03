# service-runtime/control-session Specification

## Purpose

定义固定目标上的控制连接、通道、前台输入使用权以及宿主系统权限的读取。每次输入、释放和恢复都由实际控制的实例与运行代次决定。

## Requirements

### Requirement: Preview 自动化操作与 Capture 绑定当前受管目标

控制会话 SHALL 在受管 Attempt Service 上执行，操作持续绑定原会话和当前有效控制权。

#### Scenario: Agent 操作当前 Preview

- **WHEN** Agent 在绑定的 Attempt Service 上取得 Preview 自动化租约
- **THEN** 每个受支持操作 SHALL 返回同一持久会话的新观察结果
- **AND** Human Preview 输入 SHALL 在租约期间被阻止，直至 Turn 停止或结算

### Requirement: 并行原生 Preview 按实例归属与前台租约协调

并行 Tauri Preview SHALL 将其原生窗口身份投影到各自绑定的 Attempt Service；Human 默认 SHALL 仅呈现一个显式选择的原生 Preview，跨实例原生输入 SHALL 通过共享 foreground lease 协调，而 SHALL NOT 依赖外观、前台顺序或任意窗口猜测目标。

#### Scenario: 多个 Change 运行 Tauri Preview

- **WHEN** 两个或更多 Change 的 Tauri Attempt Service 同时就绪
- **THEN** 每个原生窗口 SHALL 投影其绑定的 Change、Attempt 和 Service 身份
- **AND** 未被 Human 显式选择的原生 Preview SHALL 保持后台运行但默认隐藏

#### Scenario: Human 切换原生 Preview

- **WHEN** Human 请求显示一个就绪的 Tauri Attempt Service
- **THEN** Provider SHALL 隐藏先前呈现的受管 Tauri Preview 并显示、激活精确绑定的目标实例
- **AND** 该 presentation 变化 SHALL NOT 启动、停止或改变任何 Attempt Service 生命周期

#### Scenario: 并行 Agent 需要原生前台输入

- **WHEN** 不同 Tauri Attempt Service 的自动化操作同时需要 macOS 原生鼠标、键盘或窗口焦点
- **THEN** Provider SHALL 以共享 foreground lease 串行执行这些原生操作并按精确实例 PID 激活目标
- **AND** 操作完成或失败后 SHALL 恢复此前的 Human presentation 并释放 lease

#### Scenario: Human 关闭受管 Preview 窗口

- **WHEN** Human 对 debug Preview 模式中的受管 Tauri 窗口发出关闭请求
- **THEN** integration SHALL 隐藏该窗口而不是终止 Attempt Service runtime
- **AND** 真正停止 SHALL 继续由显式 Service lifecycle action 拥有

### Requirement: Preview 控制会话固定运行目标

系统 SHALL 从 Agent Session 的 Change 归属解析活动 Attempt 的 Preview，并 SHALL 将一次控制会话固定到一个 Attempt Service 及其运行基础。观察、动作和 Capture SHALL 使用相同绑定和有效控制权，不得在每次动作中重新选择目标或要求 Agent 重复传递可推导的归属标识。

#### Scenario: 唯一 Preview 自动绑定

- **WHEN** Session 所属 Change 的活动 Attempt 只有一个 Preview
- **THEN** 控制连接 SHALL 自动绑定该 Preview
- **AND** 后续动作与 Capture SHALL 使用该连接的固定目标

#### Scenario: 多 Preview 选择限定在当前 Attempt

- **WHEN** 当前 Attempt 有多个 Preview
- **THEN** Agent SHALL 能查看并选择该 Attempt 内的 Preview
- **AND** 系统 SHALL 拒绝其他 Attempt 的目标

#### Scenario: 按调用连接且占用可诊断

- **WHEN** Agent Turn 装配 Preview 工具
- **THEN** 系统 SHALL 不因目标尚未选择、尚未就绪或被占用而隐藏工具，且 SHALL 不在装配时取得控制权
- **AND** 列举 SHALL 只读取当前 Attempt 的 Preview；唯一目标的首次截图 SHALL 自动连接，多个目标 SHALL 要求显式选择
- **AND** 新连接 SHALL 先返回截图；未连接时的输入和 Capture SHALL 被拒绝，不自动重放

#### Scenario: 显式断开与重连

- **WHEN** Agent 请求断开或重新连接 Preview
- **THEN** 系统 SHALL 释放原控制权；新连接失败 SHALL 明确保持断开状态，不回退旧目标
- **AND** Turn 结束后保留的工具处理器 SHALL 拒绝连接和操作

#### Scenario: 运行基础变化拒绝旧会话

- **WHEN** 已绑定的 Attempt 或 Service 运行基础变化
- **THEN** 旧控制会话 SHALL 拒绝观察、动作和 Capture
- **AND** 新连接 SHALL 返回新目标观察而不是重放旧输入

#### Scenario: 控制权释放后拒绝调用

- **WHEN** 控制会话结束、被撤销或失去其租约
- **THEN** 后续请求 SHALL 被执行端拒绝
- **AND** 同一实例 SHALL 允许新的有效控制会话建立

#### Scenario: 实例操作冲突可重试

- **WHEN** Agent 控制会话的实例已有操作进行中，又收到动作、Capture 或停止删除请求
- **THEN** 系统 SHALL 明确拒绝冲突请求并允许操作结束后重试，不排队重放输入
- **AND** 其他实例 SHALL 不因该实例的执行互斥而无法取得执行权

### Requirement: Preview 工具通道保持实例隔离

系统 SHALL 仅向 Agent 提供已验证可用且绑定当前 Preview 的交互工具。浏览器存储、页面和连接 SHALL 按对应实例隔离；一个交互会话 SHALL 只有一个有效控制通道。原生扩展安装或模型名称 SHALL NOT 被解释为该 Agent 入口已经能够操作 Preview。

#### Scenario: 两个 Attempt 的浏览器独立

- **WHEN** 两个 Attempt 同时操作各自 Web Preview
- **THEN** 页面、登录存储和动作 SHALL 保持在各自实例
- **AND** 停止一个会话 SHALL NOT 关闭另一个实例

#### Scenario: 公共浏览器工具经过同一控制边界

- **WHEN** 已连接的 Web Preview 使用 Playwright MCP 工具
- **THEN** 系统 SHALL 保留上游工具名和参数，并在调用前校验当前连接、运行基础与控制权
- **AND** 系统 SHALL 返回上游文本和实际图像内容，不只返回截图文件路径
- **AND** Web 的旧自有坐标动作入口 SHALL 拒绝输入并提示使用公共工具，不保留双轨执行

#### Scenario: 浏览器工具产物限定在实例目录

- **WHEN** 公共浏览器工具请求保存截图、快照或诊断文件
- **THEN** Host 注入的实例产物目录 SHALL 决定文件位置，Agent 的 filename SHALL 仅允许普通文件名
- **AND** 路径逃逸及符号链接目标 SHALL 被拒绝；可以运行宿主代码的工具 SHALL 不暴露

#### Scenario: 本机 Web 仍使用浏览器能力

- **WHEN** Web Service 在本机运行而不是容器内运行
- **THEN** Agent 交互与 Human Capture SHALL 使用 Web 驱动
- **AND** 原生窗口展示 SHALL 被拒绝，不尝试调用 Tauri 驱动

#### Scenario: 浏览器驱动失败不重放输入

- **WHEN** 浏览器驱动退出或超过请求期限
- **THEN** 当前调用 SHALL 明确失败，执行端 SHALL 回收所属工作进程
- **AND** 恢复 SHALL 重新观察页面，不自动重放结果未知的操作

#### Scenario: 原生扩展不具备定向接入能力

- **WHEN** 当前 Agent 入口不能连接并限定到指定浏览器实例
- **THEN** 系统 SHALL 明确记录该通道不可用
- **AND** SHALL NOT 把预装扩展或提示词约定表述为已完成绑定

#### Scenario: 原生输入共享桌面

- **WHEN** 客户端操作依赖共享桌面的焦点或输入资源
- **THEN** 执行端 SHALL 对该共享资源互斥
- **AND** SHALL NOT 把不同 Preview 进程表述为可并发桌面控制

### Requirement: 原生控制仅使用宿主拥有的 Cua

Host SHALL 直接启动固定版本的 embedded Cua runtime，并经私有本地通道供 Bundle 执行窗口操作。Bundle SHALL 校验驱动报告的实际宿主身份和权限，使用已绑定的 PID、窗口及进程代次。旧 Swift 输入驱动、可配置可执行路径与旧运行记录 SHALL 失效，不兼容读取或回退。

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
- **THEN** Host SHALL 保持同一 Cua runtime 及 MCP transport，允许使用该会话最近观察产生的 AX 元素引用
- **AND** 断开、租约结束、运行代次变化或传输失败 SHALL 清理会话及子进程，旧元素引用不得跨新连接继续使用
- **AND** Agent SHALL 通过原生观察获得窗口截图、可用 AX 元素与上游拒绝或升级信号，在所属实例内选择下一步操作

#### Scenario: 原生观察保留静态结果文本

- **WHEN** 原生窗口同时包含可操作控件和不可操作的状态或结果文本
- **THEN** 连接观察必须包含同一窗口的截图、可操作元素与完整 AX 文本；后续原生观察保留上游完整结果，应用菜单仍受同一应用权限上限约束
- **AND** 不得将可操作元素数组缺项解释为结果不存在，未确认 effect 必须根据新观察判断而非自动重放

### Requirement: Preview 仅在操作需要时临时取得前台输入

Preview Computer MUST 默认后台观察和定向输入，不因截图或等待而聚焦窗口。无法后台完成的输入 MUST 返回明确的前台需求，不得静默抢占。显式前台操作 MUST 获取互斥控制、校验所属应用及窗口、允许 Human 中断，并在成功或失败后释放和恢复。

#### Scenario: 连续操作原生弹窗并释放连接

- **WHEN** Agent 在同一连接中显式请求前台操作并连续操作原生弹窗
- **THEN** Provider 保留临时显示，不在每次调用之间隐藏和重显窗口；每次输入仍检查最新观察对象；连续前台操作结束时恢复 Human 焦点，Human 中途切走后拒绝后续输入，不再次激活 Preview
- **AND** 断开、重连或 Turn 结束时仅释放该连接拥有的临时显示，不能隐藏 Human 已展示的窗口或后继连接的窗口

#### Scenario: 后台观察或操作可访问控件

- **WHEN** Agent 观察受管 Preview 或操作其支持辅助功能动作的控件
- **THEN** 操作不激活应用，不改变 Human 的前台窗口，并返回实际观察结果

#### Scenario: 输入完整原生目录文本

- **WHEN** Agent 向原生目录选择器输入含长路径、空格与 Unicode 字符的目录文本
- **THEN** 系统完整发送 Unicode 文本并返回新观察，验证必须比较应用确认回调中的实际目录，而非仅检查事件发送成功

#### Scenario: 操作需要前台键盘路由

- **WHEN** 后台模式无法完成原生快捷键或目标不支持定向输入
- **THEN** 工具明确拒绝该输入并说明需要显式前台模式，不自动切换

#### Scenario: 快捷键结束后普通点击不继承修饰键

- **WHEN** Agent 在同一前台操作序列中完成带修饰键的快捷键并发送普通点击
- **THEN** 快捷键释放事件清除该快捷键的修饰状态，普通鼠标与滚动事件不继承此前的 Control、Command、Shift 或 Option
- **AND** 原生应用收到的是普通点击，不因残留 Control 被解释为上下文菜单操作

#### Scenario: 前台操作失去目标或被中断

- **WHEN** 前台输入前目标归属改变或 Human 请求中断
- **THEN** 系统停止发送输入，释放控制并返回未完成结果，不将操作标记为验证通过

### Requirement: 原生 Preview 使用受限 Cua 原生能力

Host SHALL 从当前 Change、Attempt、Service 与控制租约解析真实运行目标并生成 Cua v3 capability manifest。原生工具参数和 MCP 结果的业务内容 SHALL 保留上游语义，返回外壳 SHALL 采用统一调用结果；Host SHALL 不再将原生输入转换为自有动作枚举。Cua SHALL 执行工具与资源上限，Host SHALL 保留进程代次、租约及共享前台互斥责任。

#### Scenario: 工作区绑定范围默认授权

- **WHEN** Agent 连接原生 Preview
- **THEN** Host SHALL 从执行端验证的进程身份生成策略，限定应用、输出目录、工具和有效期，禁止全桌面、无关应用、任意文件及进程管理
- **AND** Host SHALL 按 Sdable 默认策略自动批准该绑定范围的 manifest 并启动 bounded runtime，不要求逐连接 Human 审核；未取得有效绑定或控制租约 SHALL 保持断开

- **AND** 默认授权 SHALL 不扩大到其他 Attempt、应用或任意工作区文件；受管 Preview 的连接、观察、交互、Capture 和运行控制 SHALL 不追加操作审批且不依赖 Agent 权限模式；Settings SHALL 展示固定的目标范围与免审批策略，自动授权 SHALL NOT 记录为 Human 审核或 Accept

#### Scenario: 原生工具无损执行

- **WHEN** 有效连接请求允许的 Cua 工具
- **THEN** Host SHALL 保留固定版本上游工具 schema 的全部字段，仅将连接可推导的 pid 设为可选并在省略时注入；显式不同 pid SHALL 被拒绝。Host SHALL 保留原生参数与 content，将上游 structuredContent 的业务数据保留在统一 data 内，依本次调用是否正常履行投影标准 isError 并保留适用的其他协议元数据
- **AND** 未确认效果 SHALL 保留上游原始诊断与未知范围，不自动观察而使 token 失效，不自动重放

#### Scenario: 越界与旧入口拒绝

- **WHEN** 请求未授权工具、其他进程、输出目录外路径，或旧原生输入动作
- **THEN** 请求 SHALL 被拒绝，不回退不受限 runtime 或旧动作转换
- **AND** Web Playwright 输入与独立 Capture 的证据责任 SHALL 保持不变

#### Scenario: 策略生命周期绑定控制连接

- **WHEN** 断开、Turn 结束、运行基础变化、进程代次变化或传输失败
- **THEN** 原连接 SHALL 失效并清理所属通道，旧参数不得重放
- **AND** 新连接 SHALL 重新验证范围并自动批准生成的策略、返回新观察；不同实例保持独立

#### Scenario: 常规前置拒绝保持有效连接

- **WHEN** Agent 对有效连接提交错误工具类别、显式不同 pid、越界参数或其他已声明前置拒绝，而进程代次、租约及传输仍有效
- **THEN** 工具 SHALL 返回 isError=true 及具体原因且默认不上报，不因拒绝撤销该连接
- **AND** 修正后的有效调用 SHALL 继续使用原连接；真实租约、进程代次或传输失效 SHALL 仍使连接失效，不能为保持连接而吞掉异常

### Requirement: 原生操作权限由宿主直接投影

Host SHALL 只读取当前进程的辅助功能及屏幕录制权限，分别保留系统状态与读取失败。读取不启动驱动或执行输入。

#### Scenario: 进入操作权限区域

- **WHEN** 请求当前宿主进程的辅助功能和屏幕录制权限
- **THEN** Host SHALL 直接读两项系统状态，不启动 Cua、不截图或输入。

#### Scenario: 权限状态读取失败

- **WHEN** Host 读取失败或返回状态不合法
- **THEN** Settings SHALL 保留真实错误及重新读取入口，不把失败解释为未授权或已授权
- **AND** 授权入口 SHALL NOT 依赖驱动预检通过，用户仍可明确请求系统授权

### Requirement: 原生授权由宿主发起并经复读

Host SHALL 以已安装宿主的身份响应 Human 的权限申请，再从系统复读结果。

#### Scenario: 用户申请权限

- **WHEN** Human 显式请求某项 macOS 操作权限
- **THEN** 已安装的 Host SHALL 发起系统申请或打开对应系统设置，按实际系统复读结果返回状态。

#### Scenario: 用户返回或撤销权限

- **WHEN** 用户从系统设置返回或更改授权
- **THEN** Host SHALL 重新读取两项权限，反映撤销和未知状态，授权本身不证明目标操作成功。

### Requirement: Preview 展示与服务观察安全协作

系统 SHALL 保持每个 Service 实例操作互斥，并在有限等待后执行竞争操作或明确报告超时；不同实例 SHALL 保持独立。Preview 画面与截图 SHALL NOT 混入启动执行卡。

#### Scenario: 原生窗口展示遇到刷新

- **WHEN** 已就绪原生 Service 的刷新正在执行且 Human 请求显示窗口
- **THEN** 展示 SHALL 等待该实例锁释放后执行，SHALL NOT 因正常短时竞争立即失败

#### Scenario: 竞争操作失败或超时

- **WHEN** 前序操作失败、进程退出或等待超过预算
- **THEN** 后续操作 SHALL 安全恢复锁或明确报告有界失败，不重放前序操作且不破坏其他实例

### Requirement: 原生 Capture 锁定受管主窗口

Tauri Preview 的 Human Capture 与 Agent Computer 观察 SHALL 共用原生主窗口捕获路径。窗口选择 SHALL 同时匹配当前受管应用 PID、Host 分配给主窗口的精确标题和普通应用窗口层，不得选取同进程第一个窗口。缺失或歧义 SHALL 明确失败，不得产生可接纳图像。

#### Scenario: 同进程存在菜单栏或辅助窗口

- **WHEN** 全屏 Tauri 应用同时暴露主窗口与菜单栏或其他辅助窗口
- **THEN** Capture SHALL 只捕获精确受管主窗口，不得把菜单栏条带作为主窗口图像
- **AND** Human 与 Agent 捕获 SHALL 使用相同窗口身份规则

#### Scenario: 主窗口转换中或无法确认

- **WHEN** 原生显示转换期间主窗口暂不可见，或无法唯一匹配目标主窗口
- **THEN** 适配器 SHALL 在有限时间内等待可确认的窗口；歧义或超时 SHALL 返回明确失败，不得回退到其他窗口

### Requirement: 原生对话框观察与输入保持受管归属

Agent 原生观察 SHALL 在确认受管主窗口后，识别其所属应用的活动 modal window 或 attached sheet；观察 SHALL 明确来自该对话框而非假称主窗口。Human Capture SHALL 继续使用精确主窗口。输入 SHALL 定向发送到已确认的受管进程，并在操作前核对前台归属；SHALL NOT 向不明全局焦点发送输入。无法唯一确认窗口或对话框归属时 SHALL 明确失败。对话框关闭后 SHALL 恢复主窗口观察。Human SHALL 在所有原生 Preview 页签直接看到显示窗口入口与当前 Change 的身份。

#### Scenario: 目录选择器覆盖主窗口

- **WHEN** 当前受管 Preview 打开原生目录选择器
- **THEN** Agent SHALL 观察并操作由该应用 AX 树确认的 modal window 或 sheet
- **AND** 操作 SHALL NOT 输入到 Host 或其他应用

#### Scenario: 焦点或对话框归属无法确认

- **WHEN** 原生输入前目标应用未获得前台或无法唯一确认对话框
- **THEN** 输入 SHALL 被拒绝并保留明确诊断，不得回退到全局输入

#### Scenario: 对话框关闭后继续观察

- **WHEN** Human 或 Agent 完成或取消原生目录选择
- **THEN** 后续观察 SHALL 重新解析当前主窗口，不复用失效对话框
