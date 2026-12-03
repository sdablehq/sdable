# service-runtime/preview-target Specification

## Purpose

定义受管 Preview 的目标、绑定端点、实际观察、可用性与启停回执。交给界面或 Agent 的运行结果始终关联正在观察的 Attempt 与 Service。

## Requirements

### Requirement: Preview 反映所选 Attempt Service

系统 SHALL 使用当前 Attempt 所选的 Service 和托管材料启动 Preview，并 SHALL 呈现就绪状态或可操作的失败信息。

#### Scenario: 所选 Service 就绪

- **WHEN** 所选 Preview Service 启动并满足其就绪合约
- **THEN** 系统 SHALL 为绑定的 Attempt 呈现其可观察界面
- **AND** Preview 观察结果 SHALL 标识该 Attempt 和 Service

#### Scenario: 所选 Service 未能就绪

- **WHEN** 所选 Preview Service 在就绪前退出或超时
- **THEN** Preview SHALL 报告可操作的运行时失败
- **AND** SHALL NOT 将无关或过时的 Service 显示为已就绪

### Requirement: Preview 资格与安装进度保持局部且可诊断

Tauri 接入检查 SHALL 限于所选 Service 的托管目标；失败须返回所处阶段、底层原因及未完成状态。

#### Scenario: Tauri Preview 资格失败

- **WHEN** 所选 Tauri Service 在检查依赖、生成补丁、应用集成或验证阶段失败
- **THEN** 系统 SHALL 保留精确失败阶段、嵌套原因和未完成状态
- **AND** SHALL NOT 修改其他 Service、吞掉原始失败或将部分应用表述为已就绪

#### Scenario: Rust entry 将应用构建委托给直属模块

- **WHEN** 所选 Tauri Service 的 Rust entry 声明托管 `sdable_preview` 模块，并由一个明确声明的直属 Rust 模块调用唯一且精确的托管 builder 配置
- **THEN** Tauri Preview integration inspection SHALL 将该集成识别为完整，而不是报告不同集成冲突
- **AND** 缺失、重复或不同形态的配置 SHALL 继续失败关闭

### Requirement: Preview 技术接入由 Bundle 实现

Core SHALL 定义通用接入请求、结果和拒绝语义，Bundle SHALL 实现技术专有检查、修改生成和验证；Host SHALL 约束目标材料和写入范围。无需源码接入的能力 SHALL 明确返回不适用，不得创建虚构初始化。

#### Scenario: Tauri 接入修改绑定已检查材料

- **WHEN** Bundle 为 Tauri Preview 生成接入修改
- **THEN** Host SHALL 仅在目标材料仍匹配时应用修改并调用验证
- **AND** 材料变化、接入冲突或验证失败 SHALL 保留失败状态，不得重复注入或静默覆盖

### Requirement: Preview 展开能力由 Bundle 声明

Bundle SHALL 在包内 preview-capabilities.json 声明 expand 布尔能力，随归档摘要受到完整性校验。Core SHALL 以框架无关 PreviewCapabilities 承载，Host SHALL 在 Service 启动和刷新时从实际 Bundle 读取并持久投影。UI SHALL 只消费声明，不按 Bundle 名称推断展开支持。无声明 SHALL 表示无展开能力；无效声明 SHALL 明确失败，不静默授予能力。

#### Scenario: Web 与原生 Bundle 提供不同能力

- **WHEN** 使用当前 Web 或 Tauri Bundle
- **THEN** Web SHALL 声明 expand=true，Tauri SHALL 声明 expand=false
- **AND** 未就绪或未声明能力的 Preview SHALL 不提供展开

#### Scenario: 刷新与恢复能力

- **WHEN** Host 启动、刷新或恢复 Service 投影
- **THEN** SHALL 使用实际 Bundle 声明，保留 Capture 历史；损坏声明 SHALL 报错
- **AND** UI 切换到不支持展开的 Service SHALL 退出展开状态

### Requirement: Tauri Bundle 从受管监听进程确定应用身份

Tauri Bundle SHALL 从本次分配的 WebDriver 端点确定唯一监听 PID，核对其属于已登记的受管进程组，并从操作系统读取实际可执行路径。配置模板、编辑器与执行请求 SHALL NOT 要求或消费 applicationBinaryPath。系统 SHALL NOT 根据目录、文件名、命令文本或历史路径猜测应用。该身份 SHALL 只作为 Bundle 运行观察保存，不成为 Core 专属配置。

#### Scenario: 实际产物不使用默认名称

- **WHEN** 应用从自定义目录或带空格的路径启动并提供本次 WebDriver 端点
- **THEN** Bundle SHALL 无需用户或 Agent 提供二进制路径而绑定实际监听进程和可执行路径

#### Scenario: 监听身份缺失或不属于本次运行

- **WHEN** 监听进程不存在、无法唯一确定、无法读取可执行路径或不属于受管进程组
- **THEN** Bundle SHALL 拒绝 Ready 并保留明确诊断；启动失败 SHALL 清理本次受管资源，不停止外部进程

#### Scenario: 开发重启改变应用身份

- **WHEN** 开发监督进程仍存活而应用退出并从新路径重新启动
- **THEN** Bundle SHALL 在既有恢复预算内投影准备中，重新发现新 PID 和路径并丢弃旧窗口会话；超时 SHALL 明确失败

### Requirement: 原生 Preview 与宿主应用身份隔离

生成的 Tauri Preview 配置 SHALL 使用由当前实例确定的独立应用 identifier，隔离单实例锁和默认应用数据。系统 SHALL NOT 修改待验证源配置以实现隔离。

#### Scenario: 宿主已经运行

- **WHEN** 宿主应用已运行且创建新的 Preview 实例
- **THEN** Preview SHALL 使用不同的应用 identifier，不复用宿主单实例锁及默认数据目录

### Requirement: Preview 作为可用性已知的可选工具

Host SHALL 提供当前目标的 Preview 可用性和所支持的操作。缺少 Preview 的原因及已有材料仍可读取。

#### Scenario: 存在可用 Preview

- **WHEN** 某 Service 的 Preview 可用
- **THEN** Host SHALL 提供实际可用工具与目标，观察结果可交给证据域。

#### Scenario: 没有可用 Preview

- **WHEN** 未安装、没有适用目标或 Preview 不可用
- **THEN** Host SHALL 返回具体原因，已保留的观察材料仍可按原身份读取。

### Requirement: Preview 启停具有统一受管入口

Host SHALL 按当前绑定 Attempt 的冻结依据启停整组目标，按依赖逆序清理并报告结算。普通 stop 撤销同代控制，不取消或等待 Agent Turn，不以静态 lease 拒绝。真实在途实例操作有界互斥。重复调用沿原资源和结果恢复。

#### Scenario: 无服务目标时拒绝独立启动预览

- **WHEN** 当前 Attempt 的冻结 Basis 没有服务，或尚无 Basis 且 Change 的显式选择或继承默认目标为空，Human 或 Agent 请求独立 Preview start
- **THEN** Host SHALL 在工具准备、Workspace preparation 和运行资源操作前将操作记为失败，说明需要选择服务；SHALL NOT 返回成功的空运行
- **AND** status SHALL 从冻结 Basis 或尚未冻结的配置投影目标存在性，UI 在状态未读取、读取失败或无目标时禁用 Play，并在无目标时显示选择服务的原因；不得用当前 Binding 数量推断配置是否存在
- **AND** 有配置但执行时没有合格的有效服务也 SHALL 在 preflight 失败，提示检查服务选择和 Settings 资格；只读 status SHALL NOT 发起资格或 Node 探测
- **AND** 无 Service 的 Approve & Run 和 Resume SHALL 保持既有合法语义

#### Scenario: 尚未启动的服务配置恢复

- **WHEN** 尚无冻结 Basis 的 Change 从无目标改为显式选择或继承非空默认目标，且没有运行冲突
- **THEN** 下一次 status SHALL 恢复 Play 可用性，即使尚未创建 Binding；真实启动仍 SHALL 即时检查有效服务
- **AND** 已冻结的空 Basis SHALL NOT 因后来修改 Project 默认值而被静默替换

#### Scenario: Human 释放空闲 Preview

- **WHEN** Change 保持 Running 且没有活动 Agent Turn，Human 停止 Preview
- **THEN** Host SHALL 清理整组运行资源并报告 stopped，保留原 Workspace 与 Capture
- **AND** Change SHALL 保持原状态

#### Scenario: Agent 按需启动

- **WHEN** 已绑定 Change 的 Agent 调用 Preview start
- **THEN** Host SHALL 使用与 Approve & Run 和 Resume 相同的实现，在原 Workspace 启动并返回当前状态
- **AND** 已就绪实例 SHALL 被核验复用，断开 Preview 连接 SHALL 不停止运行时

#### Scenario: 冲突操作被拒绝

- **WHEN** 同一 Attempt 正在启停，或同一实例的真实操作尚未收束
- **THEN** Host SHALL 按所属操作已有的有界互斥规则拒绝冲突并允许重试，或在有限预算内等待后执行；不得排队重放输入或伪造停止
- **AND** start SHALL 继续遵守既有目标、Change 状态和控制占用准入；stop SHALL NOT 仅因存在活动 Agent Turn、自动化 lease 或接管记录而拒绝

#### Scenario: 停止失败后重试

- **WHEN** 服务或监督进程清理失败
- **THEN** Host SHALL 保留失败状态、错误和资源身份，允许后续 stop 重试；未确认清理不得报告 stopped

#### Scenario: 等待运行时独立启动预览

此处等待运行指 Agent 停止后的空闲事实，不表示持久运行许可或再次运行准入。

- **WHEN** Change 为 Running 且 Agent 已停止，当前 Attempt 已绑定且无提交、清理或运行时冲突，Human 或绑定 Agent 请求 start
- **THEN** Host SHALL 完成相同的工具准备、Workspace preparation 和服务启动，不因 Agent 停止历史拒绝
- **AND** Change SHALL 保持原阶段且不自动启动 Agent；停止后可在同一 Workspace 再次启动

### Requirement: Preview 状态由 Host 实时观察

Host SHALL 从既有 Runtime Store 和所属监督进程观察生成状态。启动中、就绪、停止中、已停止、失败及未知 SHALL 如实呈现。Human 界面 SHALL 在打开时持续读取有界状态，MCP status SHALL 返回同一观察；只读查询 SHALL 不启动服务。启停变化 SHALL 发布既有 Preview 投影事件。未取得新观察 SHALL 不将历史 ready 冒充当前就绪。

#### Scenario: 观察启停过程

- **WHEN** Human 打开 Preview 或 Agent 查询 status
- **THEN** 返回同一 Attempt 的服务状态及失败信息；操作进行中也 SHALL 可读

#### Scenario: 运行进程退出

- **WHEN** 已就绪运行时的监督进程退出或其观察不可读
- **THEN** 下一次状态观察 SHALL 报告失败或未知，不保留虚假的 ready

### Requirement: 操作回执按身份持续发布并可恢复读取

启停 SHALL 立即返回持久操作身份。Host 记录步骤、依赖、状态、递增 revision 和终态，发布 ActionExecution。关闭 UI 不取消操作，MCP status 按同一 ID 读取；当前桥接未接通标准 MCP progress 通知。

#### Scenario: 启停过程中展示步骤

- **WHEN** 服务启动或按逆依赖顺序停止
- **THEN** Host SHALL 流式发布该操作的实际步骤、失败及终态。

#### Scenario: 界面重连或事件乱序

- **WHEN** 一次操作观察中断后重新连接
- **THEN** 快照和事件 SHALL 按原操作身份及 revision 可读，不重做已提交操作。

#### Scenario: 启动失败进入顶部报错区

- **WHEN** 服务实际启动失败
- **THEN** Host SHALL 将同一错误归入原步骤和终态，供执行进度与调用端回读。

#### Scenario: status 读取失败操作不重新报告

- **WHEN** MCP status 成功读取一个 failed Preview 操作或历史启动失败
- **THEN** 调用 SHALL 返回 isError=false 和原操作 data，不执行启停，也不重新创造故障发生
- **AND** 当前请求的真实异常尚未被报告时，原 owner 的首次权威观察 SHALL 仍可履行报告义务，不能由 data.failed 猜测通知资格

### Requirement: Preview 检查组合原领域资格

Bundle、runtime和原生权限报告 SHALL 投影实际配置、安装身份与当次操作结果。普通查询和启动 SHALL NOT 探测环境、扫描或hash材料。系统 SHALL 删除 Xcode/RuntimeHost 环境诊断命令、Settings 诊断按钮和共享诊断状态，不建立持久资格；真实捕获、输入权限和服务运行仍由实际操作报告。

#### Scenario: Preview 部分不可用

- **WHEN** Preview 安装输入不可用或实际调用失败
- **THEN** 报告 SHALL 保留全部可完成项及原诊断，依赖未运行说明原因；权限状态仍由 Host 直接投影

#### Scenario: Xcode 与 RuntimeHost 直接执行

- **WHEN** Preview 实际操作需要 Xcode 或 RuntimeHost
- **THEN** 系统 SHALL 直接执行该操作，不要求先检查、不保存环境诊断或提供无独立业务用途的选择流程
- **AND** 实际启动、capture 或输入发生权限和运行错误时 SHALL 保留该次真实诊断，不自动重探 Xcode、Node 或 Bundle

### Requirement: Host 只投影当前运行基础所属的 Preview 目标

Host SHALL 从同一 RuntimeStore 快照解析 Preview 目标，对齐 Project、Change、Attempt、runtime revision、basis digest、有效服务及冻结 presentation。status、服务列表和刷新共用这一规则，目标存在性仍按运行选择判定，历史读取保持原身份。

#### Scenario: 空运行基础仅保留历史 Preview

- **WHEN** 同一 Attempt 已采纳空服务 Basis，历史 Binding 仍保留上一轮 Preview，界面初次读取或重新打开该 Change
- **THEN** Host SHALL 不把历史 Preview 投影为当前目标，界面 SHALL 显示无当前 Preview
- **AND** 界面 SHALL 不为历史目标发起活动查询或建立目标活动订阅，不因这些历史数据制造活动查询错误

#### Scenario: 当前和历史 Service 同时存在

- **WHEN** 再次运行把 Service A 替换为 B，或当前有多个 Preview，同时仍保留被取消的 A Binding
- **THEN** 当前候选 SHALL 只包含匹配已采纳 Basis 的 Preview，A SHALL 不参与唯一目标或显式目标选择
- **AND** 失效选择 SHALL 被清除；无有效显式选择时，唯一当前目标 SHALL 可自动选择，多个当前目标 SHALL 等待显式选择

#### Scenario: 同名 Service 的旧基础或已取消 Preview 能力

- **WHEN** Binding 的 Service ID 仍可见，但运行修订或 Basis digest 与当前基础不一致，或当前有效服务不再声明 presentation
- **THEN** 该 Binding SHALL 不被投影为当前 Preview，界面 SHALL 不因 Service ID 相同而对其读取当前活动
- **AND** Host 活动接口 SHALL 继续拒绝该不合格目标；投影 SHALL 不改写 Binding 身份以使其通过

#### Scenario: 当前 stopped Preview 仍可读取活动

- **WHEN** Preview 已停止，但 Binding 仍匹配当前 Basis 且该服务继续声明 presentation
- **THEN** 该 Preview SHALL 保持当前目标资格，活动接口 SHALL 可返回其真实当前活动
- **AND** 窗口显示、输入与 Capture SHALL 继续遵循各自就绪及控制权准入，停止 SHALL 不被当作历史归属

#### Scenario: 刷新与恢复使用同一目标投影

- **WHEN** 界面从 Project 投影、服务列表、Preview status 或单 Service 刷新取得 Binding，或 App 重新打开后恢复读取
- **THEN** 各入口 SHALL 按其读取的当前快照提供一致的 Preview 资格，不得通过增量返回重新暴露历史 Preview 为当前目标
- **AND** 仅保存下一次 Service 选择 SHALL 不改变这些入口的本轮目标；启动目标存在性 SHALL 继续按既有 Basis 或未冻结配置规则产生

#### Scenario: 当前目标筛选保留历史读取

- **WHEN** 某历史 Binding 不再被投影为当前 Preview，Human 或 Agent 通过已有历史路径读取日志或 Capture
- **THEN** 系统 SHALL 保留其原始归属与可读材料，不因当前目标筛选删除或改写 Binding、Preview、日志或 Capture
- **AND** 这些历史材料 SHALL 不因可读而成为当前活动目标、控制会话或新运行的证明

### Requirement: Preview 与 Agent 生命周期独立

Preview 和 Agent SHALL 分别启停并结算各自拥有的资源。普通 stop 仅撤销本次控制，Human 显式接管仍须定位确切的 Turn。

#### Scenario: 活动 Agent Turn 期间停止 Preview

- **WHEN** Human 或绑定 Agent 在活动 Turn 或其 Preview 控制 lease 仍存在时请求 Preview stop
- **THEN** Host SHALL 受理自身生命周期允许的 stop，撤销旧控制依据，按既有有界实例操作规则回收所属资源
- **AND** SHALL NOT 请求、等待或取消该 Agent，不由 Preview 操作改变其生命周期状态，不阻止该 Session 开始合法的新 Turn

#### Scenario: 停止时旧控制仍被持有

- **WHEN** Preview stop 已进入关闭边界，旧 Human viewer、自动化 lease、接管记录或保留的工具处理器仍存在
- **THEN** 旧观察、输入、Capture、连接及迟到结果 SHALL 不得重新取得该代次执行权，也不得作用于后续新运行
- **AND** 静态 lease SHALL NOT 阻止关闭；已有在途实例操作 SHALL 有界收束，不能以撤销 lease 推断真实操作已完成

#### Scenario: Agent 停止或断开而 Service 仍运行

- **WHEN** Agent Turn 停止、结算或断开 Preview 控制连接
- **THEN** Host SHALL 仅释放该 Turn 的控制通道及所属临时控制资源，保留 Service 与 Preview 运行
- **AND** 新 Turn SHALL 在当前运行仍有效时通过新连接和新观察继续；其他 Session / Turn SHALL 不受旧释放影响

#### Scenario: 显式组合停止分别结算

- **WHEN** Human 明确请求 Change 停止、Project 停止或 App 退出，且该动作同时拥有 Agent 和运行资源关闭权限
- **THEN** 上层 SHALL 分别调用 Session / Turn 与 Preview 所属边界，记录各自成功、待确认或失败；独立 Preview 子操作 SHALL 不复用 Agent 停止 fence
- **AND** 一个边界失败 SHALL 保留主错误和次生失败，不跳过其他允许关闭的独立 owner，不提前报告组合完成

#### Scenario: 显式接管仍定位确切 Turn

- **WHEN** Human 使用明确的“接管并取消 Turn”动作取得被占用 Preview 的输入权
- **THEN** 该动作 SHALL 继续按 `unify-web-preview-context` 的“Human 接管实际占用的 Web Preview”定位并停止确切占用 Turn
- **AND** 普通 Preview stop SHALL NOT 隐式执行此动作，接管记录存在本身也 SHALL NOT 阻止 Preview stop
