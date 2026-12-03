## MODIFIED Requirements

### Requirement: Preview 反映所选 Attempt Service

系统 SHALL 使用当前 Attempt 所选的 Service 和托管材料启动 Preview，并 SHALL 呈现就绪状态或可操作的失败信息。每个 Web Attempt Service 的同一次运行 SHALL 仅拥有一个受管浏览器上下文；Human 画面、Agent 浏览器工具与正式 Capture SHALL 引用其中同一个权威当前页面。其他 Attempt Service SHALL 保持独立。

#### Scenario: 所选 Service 就绪

- **WHEN** 所选 Preview Service 启动并满足其就绪合约
- **THEN** 系统 SHALL 为绑定的 Attempt 呈现其可观察界面
- **AND** Preview 观察结果 SHALL 标识该 Attempt 和 Service

#### Scenario: 所选 Service 未能就绪

- **WHEN** 所选 Preview Service 在就绪前退出或超时
- **THEN** Preview SHALL 报告可操作的运行时失败
- **AND** SHALL NOT 将无关或过时的 Service 显示为已就绪

### Requirement: Preview 观察结果不改变生命周期

系统 SHALL 将 Preview Capture 视为观察材料，其接纳和适用性与生命周期转换及 Human Accept 保持独立。

#### Scenario: Human 捕获 Preview

- **WHEN** Human 捕获当前 Preview
- **THEN** Web Capture SHALL 从当前受管页面新鲜采集当前视口原图，保留实际地址、观察时间与既有验证基础，不新建浏览器、不导航到输入地址、不把压缩显示帧当作原件
- **AND** 该 Capture MAY 通过 Evidence 边界被接纳为 Evidence
- **AND** 仅凭该 Capture SHALL NOT 改变 Change Stage 或记录 Human Accept

#### Scenario: Capture 期间目标失效

- **WHEN** 正式 Capture 执行期间其页面身份或绑定的运行基础失效
- **THEN** Host SHALL 拒绝将结果登记为原目标的有效 Capture，并保留明确诊断
- **AND** 其他正在执行的页面操作与 Capture SHALL 遵守同一实例操作互斥，不排队重放未知操作

### Requirement: Preview 自动化操作与 Capture 绑定当前受管目标

系统 SHALL 将 Requirement 场景的 Guide 作为 Project 权威记录，并 SHALL 将一次 Preview 自动化 Turn 约束到绑定的 Attempt Service。运行时就绪 SHALL NOT 表示场景已到达，最终 Capture SHALL 明确绑定当前 Requirement 并携带 Evidence rationale。

#### Scenario: Agent 操作当前 Preview

- **WHEN** Agent 在绑定的 Attempt Service 上取得 Preview 自动化租约
- **THEN** 每个受支持操作 SHALL 返回同一持久会话的新观察结果
- **AND** Human Preview 输入 SHALL 在租约期间由执行端阻止，直至 Turn 停止或结算且所属在途操作与控制释放完成
- **AND** 可见的 Web Human 画面 SHALL 持续投影 Agent 正在操作的同一当前页面；导航、刷新、切页与实际视口修改 SHALL 使用相同控制边界

#### Scenario: Agent 提交最终 Capture

- **WHEN** Agent 请求将当前 Preview Capture 用作 Requirement 观察
- **THEN** Host SHALL 要求精确的当前 Requirement key 和非空 Evidence rationale
- **AND** Capture SHALL 继续经过独立的 Evidence admission 才能满足 Requirement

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
- **AND** Web 浏览器 SHALL 由 Preview 运行持有；正常 disconnect 或 Turn 结束 SHALL 保留仍有效的页面及浏览器存储，不重建或刷新 Human 页面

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

#### Scenario: Human 接管实际占用的 Web Preview

- **WHEN** Human 请求接管被 Agent 占用的 Web Preview
- **THEN** Host SHALL 从该 Preview 的控制权归属定位实际占用 Turn，复用既有 Turn 停止路径并拒绝该 Turn 的后续操作，不依据当前聊天选择猜测占用者
- **AND** Human 输入 SHALL 在在途操作与释放完成前保持不可用；收尾 SHALL 有界且可见，不能仅因停止请求已发送就宣告可操作；不能确认停止或释放时 SHALL 保留不可输入状态与可重试失败
- **AND** 未知结果 SHALL 明确报告且不重放；页面仍有效时 SHALL 保留现场并在接管前提供新观察
- **AND** 停止 SHALL 仅作用于该租约记录的确切 Session 与 Turn，其他 Turn 或稍后开始的 Turn SHALL 不受延迟请求影响

#### Scenario: 后续 Turn 从 Human 修改后的页面继续

- **WHEN** Human 在接管后修改当前页面，后续 Agent Turn 再次连接同一有效 Preview
- **THEN** 新连接 SHALL 返回该页面的新观察并重新确定操作目标，不恢复旧页面、旧控制权或排队输入
- **AND** Agent SHALL 不重复填写可由 Host 推导的浏览器、页面或运行标识

### Requirement: Preview 工具通道保持实例隔离

系统 SHALL 仅向 Agent 提供已验证可用且绑定当前 Preview 的交互工具。浏览器存储、页面和连接 SHALL 按对应实例隔离；同一 Web 实例的 Human 与 Agent SHALL 共享受管浏览器，但同一时刻 SHALL 只有一个有效输入所有者，Agent 会话 SHALL 只有一个有效控制通道。原生扩展安装或模型名称 SHALL NOT 被解释为该 Agent 入口已经能够操作 Preview。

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

#### Scenario: Human 输入不能绕过控制权

- **WHEN** Human 页面输入、导航、刷新、切页或视口变更请求到达 Host
- **THEN** Host SHALL 在执行边界验证当前实例、页面与有效输入权，拒绝 Agent 持有控制权期间或来自失效页面与旧视口的输入
- **AND** 前端禁用状态 SHALL 仅为投影；Human 输入通道 SHALL 不作为另一套 Agent 坐标工具暴露

### Requirement: Preview 画面和原件分层呈现
系统 SHALL 把 Preview 操作集中于顶部，提供画面与截图；展开 SHALL 仅在 Bundle 声明允许时提供，并保持同一浏览实例且不得称为被测 OS 原生全屏。原生窗口的画面区域 SHALL 留空，不以历史截图代替实时画面；截图仅在截图页呈现。显示窗口 SHALL 仅在所选 Service 和 Preview 均就绪时出现。Capture SHALL 按 Attempt、Service 定位，显示引用及要求关联且不得把关联冒充有效 Evidence。

#### Scenario: 展开及切换截图
- **WHEN** Human 展开或收起 Web Preview 并切换截图
- **THEN** 浏览实例 SHALL 保持，原件 SHALL 使用现有 Capture，不重复上传

#### Scenario: 删除截图时按需读取仍在进行
- **WHEN** Human 删除一个 Capture，而界面为该 Capture 发起的按需读取仍在进行或尚未完成展示
- **THEN** 删除成功后截图页 SHALL 移除该 Capture，并忽略该 Capture 已过期的读取结果或读取失败
- **AND** 删除失败或未删除 Capture 的真实读取失败 SHALL 继续呈现，不得被当作删除成功而隐藏

#### Scenario: 原生窗口未就绪与恢复
- **WHEN** 原生 Service 未启动、启动中、失败或停止
- **THEN** SHALL 不显示“显示窗口”，不把历史截图放入画面区域
- **AND** 恢复为 Service 与 Preview 均 ready 后 SHALL 提供显示窗口；截图页仍可查看历史 Capture

#### Scenario: 历史错误不透传到执行画面
- **WHEN** 所选 Service 或 Preview 保存有历史错误，包括恢复就绪后仍保留的错误
- **THEN** 执行画面 SHALL NOT 将这些历史错误字段透传为页面告警
- **AND** 当前用户操作的失败 SHALL 继续即时呈现，历史诊断 SHALL 通过已有启动记录与诊断入口查看

#### Scenario: Web 展示重连保留操作现场

- **WHEN** Web Preview 展开、收起、切换画面与截图页签，或画面订阅断开后重连，且其浏览器仍有效
- **THEN** 展示 SHALL 继续引用同一受管页面，保留登录、未提交表单、滚动与页面内存；仅展示变化 SHALL 不导航或重建浏览器
- **AND** 断线画面 SHALL 明示过时并拒绝输入，重新获得当前页面与视口观察后才允许受控输入

## ADDED Requirements

### Requirement: Web Preview 当前页面与显示流由单一浏览器拥有

Web Browser worker SHALL 持有唯一 BrowserContext 及一个权威当前 Page，Human 画面、输入、公共浏览器工具和 Capture SHALL 从同一页面目标执行。请求响应与实时画面 SHALL 分流且资源有界；画面订阅、Agent Turn 与 Preview 运行 SHALL 使用各自已有生命周期，不新增暂停运行实体。

#### Scenario: 共享现场在 Human 与 Agent 之间连续传递

- **WHEN** Human 在 Web Preview 登录、填写未提交表单或滚动后，Agent 连接并继续操作
- **THEN** Agent SHALL 观察到同一页面状态，Human SHALL 看到 Agent 操作造成的页面变化
- **AND** 正式 Capture SHALL 来自这一连续现场；Capture SHALL 不重新访问路由或建立第三个上下文

#### Scenario: 同地址标签页与弹窗保持当前目标一致

- **WHEN** Human 或 Agent 切换标签页、创建弹窗或关闭当前页面，包括多个页面具有相同 URL 的情况
- **THEN** Browser worker SHALL 依据真实页面身份同步当前操作目标、显示流和 Capture，不能通过 URL、标题或前台顺序猜测页面
- **AND** 旧页面画面及输入 SHALL 不得作用于新目标；仍有效的其他页面 SHALL 保持其所属上下文
- **AND** 单一浏览器驱动 SHALL 决定当前标签页；弹窗不自动抢占已选页面，关闭当前页时选择其右邻或最后一个左邻；最后一页关闭后 SHALL 显示无可用页面，旧输入不得触发隐式新建

#### Scenario: Human 浏览器交互映射到当前页面

- **WHEN** 有输入权的 Human 通过内嵌画面点击、拖动、滚动、键盘输入、中文组合输入、选择文本或复制粘贴
- **THEN** 输入 SHALL 依据实际页面视口与坐标变换作用于该页面，组合文本 SHALL 不重复提交或被误当作快捷键
- **AND** 有效输入交互与新鲜页面图像 SHALL 形成可验证闭环，不得以仅能显示图片宣称完整可操作
- **AND** 输入权、目标或主文档失效后，尚未执行的旧输入及迟到结果 SHALL 不进入新控制阶段；已按下的 Human 键与鼠标 SHALL 在失焦、目标变化或 Agent 新观察前由浏览器 owner 释放，释放失败 SHALL 阻止交接

#### Scenario: 慢速或断开的画面消费者

- **WHEN** Human 画面消费者处理缓慢、暂时隐藏或断开
- **THEN** Browser worker SHALL 有界保存最新展示帧，命令响应 SHALL 不被画面数据误识别或无限积压
- **AND** 展示断开 SHALL 不结束仍有效的 Agent 控制与 Preview 浏览器；旧帧 SHALL 不作为新的操作或正式 Capture 依据

#### Scenario: Web 画面订阅随可见性启停

- **WHEN** 已就绪的 Web Preview 画面首次可见，或 Human 从同一 Change 的详情、讨论或截图切回画面
- **THEN** Host SHALL 通过对应显示租约发送最新观察，再由 Browser worker 的新观察驱动后续推送；前端 SHALL 不周期查询画面
- **AND** Human 切到详情、讨论或截图时，Host SHALL 停止向该显示订阅发送画面；旧订阅的迟到消息 SHALL 不进入恢复后的画面或启用旧输入
- **AND** 恢复展示 SHALL 保留同一浏览器页面、未提交输入与页面内存，并在收到当前观察前保持输入关闭
- **AND** 显示失败 SHALL 结束对应订阅并呈现既有重连入口；仅切换显示 SHALL 不重载、导航或重建页面，也不改变 Service 或 Agent 控制生命周期

#### Scenario: 共享浏览器故障明确丢失现场

- **WHEN** 当前 Page 或 BrowserContext 崩溃、退出或无法确认其身份
- **THEN** Host SHALL 撤销该浏览器目标的有效操作依据并投影所属错误，Human 与 Agent SHALL 看到同一个不可用现场
- **AND** 恢复 SHALL 明确建立新目标并重新观察，不静默新建页面继续旧输入，也不承诺恢复丢失的未提交状态
- **AND** 浏览器故障 SHALL 不被伪装成 Service 已停止或已恢复，服务事实继续由服务 owner 决定

#### Scenario: Preview 启停沿用运行边界

- **WHEN** Human 使用既有 Preview 启动或停止入口
- **THEN** 操作 SHALL 保持精确 Attempt 运行作用范围，并遵循 `complete-attempt-runtime-lifecycle` 的独立生命周期与有界实例操作规则；普通 Preview stop SHALL 不请求、等待或取消 Agent，也不以活动 Turn 或静态控制 lease 拒绝停止；停止 SHALL 回收对应运行拥有的浏览器，旧请求 SHALL 失效
- **AND** Agent Turn 停止与控制释放 SHALL 不自行停止 Service；现有 Play/Pause 图标 SHALL 不被重新解释为一套独立 Agent 暂停生命周期
- **AND** 浏览器回收 SHALL 遵守既有进程退出 owner，临时资源回收 SHALL 不删除已经登记的 Capture
