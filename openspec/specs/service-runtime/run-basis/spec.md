# service-runtime/run-basis Specification

## Purpose

定义项目默认目标、下一轮选择与已绑定 Attempt 的冻结执行基础。服务图使用已选的执行材料，依赖的实际结果和失败决定下游是否能够启动。

## Requirements

### Requirement: Project 默认启动目标由 Change 继承

Core SHALL 以 Project 默认目标、Change 显式覆盖及当前有效资格解析选择，并在显式运行时冻结目标和传递依赖。

#### Scenario: 新 Change 继承默认目标

- **WHEN** Change 没有显式覆盖且 Project 默认目标为 Web 且 Web 及其依赖均 ready
- **THEN** 执行准入、Agent 上下文与 Attempt basis SHALL 一致包含 Web 及全部传递依赖

#### Scenario: 显式空覆盖与恢复继承

- **WHEN** Human 将 Change 目标覆盖为空或清除覆盖
- **THEN** 前者 SHALL 不启动 Service，后者 SHALL 重新继承 Project 默认目标

#### Scenario: 运行快照保持稳定

- **WHEN** Project 默认目标在 Attempt 运行后改变
- **THEN** 已绑定 Attempt SHALL 保留其 basis，新 Attempt SHALL 使用最新默认目标

#### Scenario: 无效目标拒绝

- **WHEN** 默认目标重复、不存在或删除仍被默认目标引用的 Service
- **THEN** Core SHALL 拒绝操作并保留原配置

#### Scenario: 默认目标未 ready 与恢复

- **WHEN** 默认目标自身或其传递依赖缺少有效资格，或当前 Node 基础改变
- **THEN** 该默认目标 SHALL 不进入有效选择，界面不自动勾选，执行准入和 Agent 上下文 SHALL 使用同一解析结果
- **AND** 资格恢复后未覆盖的 Change SHALL 重新继承该目标，不修改 Project 默认配置

#### Scenario: 显式选择保持 Human 意图

- **WHEN** Human 保存显式空集合或非默认 ready 服务，随后默认目标资格改变
- **THEN** 系统 SHALL 保留显式选择；未 ready 服务 SHALL 不允许新增勾选，已有显式选择失去资格时仍可取消且执行门禁继续拒绝该服务

#### Scenario: 首版摘要切换后续接运行

- **WHEN** 已有 Attempt 在切换后重开，随后用同一项目新建 Attempt
- **THEN** 已有 Attempt SHALL 按原冻结依据续接，新 Attempt SHALL 使用当前正式依据摘要及本次实际选中的服务。

### Requirement: Tilt 执行 Attempt 依赖图

活跃 Attempt SHALL 持有私有 Tilt 配置。依赖成功或首次就绪后才启动下游，应用热更新不重复启动 Tilt。安装与缺失处理由独立安装叶子约定。

#### Scenario: 准备失败与恢复

- **WHEN** 准备命令失败后 Human Resume
- **THEN** 失败 SHALL 阻断消费者，恢复 SHALL 复用既有准备重试与成功回执语义

#### Scenario: 独立分支

- **WHEN** 一个启动分支失败
- **THEN** 依赖分支 SHALL 保持未就绪，独立分支 SHALL 可以运行，不自动级联重启已就绪服务

#### Scenario: 多 Attempt 隔离

- **WHEN** 两个 Attempt 同时运行且其中一个停止或重启
- **THEN** 运行身份、目录、端口与日志 SHALL 隔离，另一个 SHALL 不受停止及旧运行输出影响

### Requirement: Attempt 执行不要求 Service Binding

系统 SHALL 允许 Change 在未选择任何 Service 时创建并运行 Attempt。Service SHALL 仅作为 Attempt 内部的可选执行实例；只有被选择的 Service 才受资格和就绪门禁约束。

#### Scenario: Change 没有选择 Service

- **WHEN** Human 批准一个没有 Service 选择的 Change 运行
- **THEN** 系统 SHALL 创建 Attempt Runtime Basis 并允许 Attempt 运行
- **AND** SHALL NOT 创建虚构的 Service Binding 或 Preview

#### Scenario: Change 选择了 Service

- **WHEN** Human 批准一个选择了一个或多个 Service 的 Change 运行
- **THEN** 系统 SHALL 仅为所选 Service 及其依赖创建 Attempt Service Binding
- **AND** 这些 Service 的资格或就绪失败 SHALL 仅阻止依赖它们的执行能力

### Requirement: Runtime 统一使用 Human 选择的 Node 执行基础

服务 Provider SHALL 消费显式选择的 Node，项目 Service 使用所属 Bundle 准备的执行环境；实际失败按原错误结算。

#### Scenario: 已选择受支持 Node

- **WHEN** Host 使用选定 Node 启动服务 Provider
- **THEN** Host SHALL 使用所选执行入口；本机项目 Service 使用默认 Shell 初始化后的工具选择，Host 不覆盖其 PATH。

#### Scenario: 显式选择的 Node 无效

- **WHEN** 操作缺少实际必需的 Node 入口，或使用现有输入执行失败
- **THEN** 工具 SHALL 分别报告未配置或实际执行失败，不因历史诊断拒绝已有配置，不静默回退
- **AND** SHALL NOT 重跑 Node/npm/OpenSpec 版本命令

### Requirement: Service 准备与启动使用明确执行环境

系统 SHALL 以 Service 执行配置确定项目 Setup 和 Start 的环境。容器镜像 SHALL 可配置并明确承担工具来源，Setup 与 Start SHALL 在同一环境消费兼容产物。本机 Setup 与 Start SHALL 在同一个用户默认登录交互 Shell 中连续执行；Host SHALL NOT 注入自己的 Node PATH。配置与执行归属 SHALL 遵循 service-definition 的「Service 创建与写入使用所属 Bundle 的完整配置合约」Requirement 和run-basis 的「Bundle 持有连续执行上下文」Requirement。历史资格通过 SHALL NOT 证明新工作区或新容器已准备。

#### Scenario: 自定义镜像内执行 Setup 和 Start

- **WHEN** Service 选择自定义容器镜像并执行启动测试
- **THEN** 系统 SHALL 在该镜像对应环境内顺序执行 Setup 和 Start
- **AND** 工具缺失或 Setup 失败 SHALL 阻止 Start 并保留具体诊断

#### Scenario: 新环境不复用过期准备结论

- **WHEN** 镜像、执行配置、依赖材料或产物所在环境改变
- **THEN** 系统 SHALL 重新验证相应准备基础
- **AND** SHALL NOT 仅凭旧资格结果跳过新环境所需准备

#### Scenario: Tauri 静态资源完成后再编译

- **WHEN** Tauri Preview 将有限的 beforeBuildCommand 用于静态前端准备
- **THEN** Bundle SHALL 使用 Tauri 的等待配置，在该命令成功完成后才编译和启动客户端
- **AND** 准备失败 SHALL 阻止后续编译，不把缺失资源误判为运行时就绪失败

### Requirement: Bundle 持有连续执行上下文

Bundle SHALL 完成环境准备、上下文绑定、Setup、Start、就绪和观测。Host SHALL 使用公共阶段协议记录结果，不拆分 Shell 状态。

#### Scenario: 本机 Setup 状态传入 Start

- **WHEN** 用户 Shell 初始化成功且 Setup 修改导出变量、工具选择或工作目录
- **THEN** Start SHALL 在同一 Shell 中观察这些变化且没有 Host Node PATH 覆盖

#### Scenario: Setup 或环境初始化失败

- **WHEN** 初始化超时、失败或 Setup 非零退出
- **THEN** SHALL 保留精确阶段并阻止 Start，停止所属资源

#### Scenario: 容器和本机共用执行合约

- **WHEN** Web、backend 或 Tauri 被资格测试或真实 Attempt 启动
- **THEN** SHALL 使用同一 Bundle 请求/结果协议及该 Bundle 的执行路径

#### Scenario: Tauri Provider 经 Service 入口导入

- **WHEN** Service Bundle 入口导入 Tauri Provider 启动运行
- **THEN** Provider SHALL 从自身模块目录定位已打包的进程身份适配器，不受进程入口目录影响
- **AND** 启动失败后的清理和重试 SHALL 使用同一资源归属

### Requirement: 显式运行采纳选择与资源替换保持一致

Approve & Run 和 Human 明确再次运行 SHALL 采纳该次准入输入的选择及其依赖闭包，并复用 AttemptRuntimeBasis 的既有版本和摘要表达实际新基础。同一 Attempt MAY 采纳新的运行基础；普通读取、App 恢复及独立 Preview 启停 SHALL 不因此采纳未应用的新选择。新基础发布前 SHALL 由既有 owner 根据旧 Basis、Binding 和运行回执完成必要资源清理；不得按新选择遗漏被取消的资源。空选择与非空选择 SHALL 使用相同采纳边界，空图不创建 Service、Tilt 或伪造 Node 基础。

#### Scenario: 有服务切换为空选择

- **WHEN** 本轮运行选择 A，Human 保存空选择并明确再次运行
- **THEN** Host SHALL 确认旧 A 及其依赖和监督资源已收束，再提交空 Basis 并允许 Agent 执行
- **AND** 空运行 SHALL 不创建虚构 Binding、Preview 或 Node 身份

#### Scenario: 空选择切换为服务

- **WHEN** 本轮冻结选择为空，Human 保存 B 并明确再次运行
- **THEN** Host SHALL 对本次 B 及其依赖完成资格检查并采纳非空基础，不因原 Basis 为空而忽略此次明确操作

#### Scenario: 替换服务及其依赖

- **WHEN** Human 把下一次选择从 A 改为 B 并明确再次运行
- **THEN** 新运行 SHALL 使用 B 的完整依赖闭包，旧 A 及本次不再需要的资源 SHALL 由旧运行 owner 收束
- **AND** 清理 SHALL 不作用于其他 Attempt，不删除 Workspace 或历史 Evidence

#### Scenario: 旧运行清理失败

- **WHEN** 再次运行在旧资源清理或归属确认时失败
- **THEN** 系统 SHALL 保留可定位失败与已完成步骤，不发布新 Basis、不启动新服务
- **AND** 后续显式重试 SHALL 从既有回执和实际资源状态继续，不猜测成功

#### Scenario: 新运行失败和恢复

- **WHEN** 新基础保存失败，或新基础已提交而后续启动失败
- **THEN** 系统 SHALL 分别保留原基础或已提交的新基础及真实失败，沿现有补偿清理本次创建资源
- **AND** 恢复 SHALL 不静默回退旧选择、不宣称已停止的旧运行仍在运行、不自动重放结果未知的业务操作

### Requirement: 异步 Service 校验保持原有提交与冻结边界

Host SHALL 在所属异步边界完成 Bundle 配置协议，再将 owned 已验证事实交给既有同步 Core 操作。迁移 SHALL NOT 改写历史冻结配置、绕过资格或 revision、提前释放使用租约或把 Core 事务锁跨越 await。

#### Scenario: 新增运行服务选择完成异步配置校验

- **WHEN** Human 在异步命令中新增选中 Service
- **THEN** Host SHALL 等待配置校验并继续既有资格准入，失败 SHALL 返回诊断并保留原选择
- **AND** 取消已有选择和显式空选择 SHALL 保留既有语义

#### Scenario: 冻结与同步提交使用已验证事实

- **WHEN** 启动测试或 Attempt basis 建立需要 Bundle 配置
- **THEN** 协议校验 SHALL 在明确边界完成，Core SHALL 在原 owner、revision 和原子提交边界消费结果
- **AND** 已冻结 basis SHALL 按既有恢复规则回读，不因迁移重写或推断新配置

### Requirement: 执行入口只消费实际所需的执行输入

服务操作 SHALL 只消费该次选定目标实际需要的执行材料；执行失败保留所属错误和恢复责任。

#### Scenario: 不适用的依赖不参与准入

- **WHEN** 有效服务图为空
- **THEN** 服务入口 SHALL 跳过无关 Tilt、Bundle 和服务专属 Node 要求；其他所需执行输入由请求方各自判断。

#### Scenario: 运行捕获后配置改变

- **WHEN** 操作已捕获执行输入或冻结运行基础，随后 Human 修改相关配置或安装身份
- **THEN** 原 owner SHALL 按既有 revision、运行占用和关闭规则拒绝过期提交或保留原运行，不在中途切换入口
- **AND** 新操作 SHALL 直接使用新配置或已发现入口；SHALL NOT 为发现变化扫描磁盘

#### Scenario: 真实失败保持原错误和恢复责任

- **WHEN** 已有配置或发现入口可用，但实际进程启动、模块加载、语义校验、认证或协议失败
- **THEN** 失败 SHALL 保留生产者的稳定错误身份和诊断，补偿失败通过原 handling_failed 附加
- **AND** 环境 owner SHALL 不启动全环境失效、自动扫描、静默回退或业务重放；显式重试仍遵循原去重、未决操作和恢复合约

### Requirement: Service 启动使用已绑定的依赖结果

运行依赖其他 Service 时，Host SHALL 提供已绑定的依赖结果，Bundle SHALL 解释专属环境映射，缺失依赖 SHALL 阻止启动。

#### Scenario: Service 引用另一个 Service 端口

- **WHEN** 运行依赖其他 Service
- **THEN** Host SHALL 提供已绑定依赖结果；Bundle SHALL 解释专属环境映射；缺失依赖 SHALL 阻止启动

### Requirement: Bundle 配置按修订冻结

Host SHALL 分配保存位置并对配置保存执行修订检查。运行 SHALL 固定配置内容及 Bundle 版本和摘要，配置和运行目录 SHALL 分离。

#### Scenario: 修改配置不改变正在执行的运行

- **WHEN** Service 被编辑或 Bundle 升级
- **THEN** 已创建运行 SHALL 继续引用原始冻结材料，下一次运行才可使用新材料

#### Scenario: 旧配置明确失效

- **WHEN** 输入旧技术字段配置或不支持的格式
- **THEN** SHALL 明确拒绝并要求重建，不自动迁移或保留旧执行入口
