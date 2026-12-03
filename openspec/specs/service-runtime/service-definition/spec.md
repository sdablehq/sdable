# service-runtime/service-definition Specification

## Purpose

定义 Project 内独立运行服务的身份、配置、依赖边和整体资格。Host 与 Core 在保存及读取时使用所属 Bundle 的契约，项目中的显式选择据此取得可用目标。

## Requirements

### Requirement: 环境图使用唯一依赖定义

Core SHALL 持有唯一依赖 DAG，图和配置工具消费同一组边。循环或不存在的边不得持久化。

#### Scenario: 编辑依赖

- **WHEN** Human 移除依赖连线
- **THEN** Core SHALL 校验并保存同一依赖关系，图与表单重新读取相同结果。

#### Scenario: 循环依赖

- **WHEN** 连线导致循环或引用不存在的节点
- **THEN** 系统 SHALL 拒绝保存并说明原因，不启动部分无效图

### Requirement: 启动项以整体执行验证

Host SHALL 以项目当前默认启用启动项的完整依赖闭包作为唯一测试范围，在一个临时工作区中按依赖就绪顺序执行，共享依赖只启动一次。用户主动测试 SHALL 使用当前已安装 Bundle 校验参与 Service 的配置，新 Bundle 拒绝配置时明确失败，不回退。已冻结 Attempt 不受更新影响。运行开始后 SHALL 固定配置、版本、目标引用、Node 与工作区准备命令。

#### Scenario: 多节点整体启动与失败清理

- **WHEN** 用户从启动项图触发测试
- **THEN** Host SHALL 持久化整体和逐节点阶段、日志、失败及版本，全部节点就绪并清理成功后才记为通过
- **AND** 失败 SHALL 阻止后续启动并逆序清理本次资源；清理失败保留工作区，下一次主动测试先恢复清理，不重复创建资源
- **AND** 分配工作区前的 Bundle 解析与配置校验失败 SHALL 同样结算为失败并进入清理，不得因同步调用跨入异步执行边界而遗留永久运行中的初始记录

#### Scenario: 更新配置后保留上次结果但资格失效

- **WHEN** 配置、依赖、启用目标、Node 或工作区准备发生变化
- **THEN** 上次整体结果 SHALL 保留，但当前配置的通过资格失效，不自动测试
- **AND** 用户再次测试才替换显示的最新记录；旧单节点测试入口与协议 SHALL 移除，旧记录不冒充整体测试

#### Scenario: 仅升级 Preview 后保留资格并提示

- **WHEN** 配置与测试范围未改变，仅参与测试的 Preview Bundle 版本发生升级
- **THEN** SHALL 保留上次结果及通过资格，以非阻断 warning 标明已测试版本和当前版本，明确新版本尚未测试
- **AND** 主动重测 SHALL 固定当前兼容版本及摘要；失败结果 SHALL 取代旧通过，协议或配置不兼容 SHALL 阻止执行而非仅提示

#### Scenario: 用户取消正在执行的测试

- **WHEN** 用户在执行页点击取消
- **THEN** Host SHALL 按当前测试身份登记取消，停止启动后续节点；已发出的操作在既有超时内收束后逆序清理资源，取消结果不得授予通过资格
- **AND** UI SHALL 显示等待操作收束和清理的状态，不提前宣告已停止；过期测试身份不能取消另一轮测试，分支选择页取消不启动测试

### Requirement: Service 接入资格独立于 Change 分支

系统 MUST 将当前 Service 配置与 Node 执行基础的一次成功资格测试作为项目接入能力。测试分支和 Setup 材料仅作为测试来源，不得作为后续 Change 的逐分支前置门禁。实际 Attempt MUST 在自身绑定 Workspace 执行 Setup 与启动检查；历史通过不得覆盖本次失败。Settings 与执行入口 MUST 使用同一资格规则。

当前 Node 基础 MUST 取自明确配置或必要已发现入口，而非每次资格读取的进程探测。Service digest、目标与既有运行依据 MUST 由同一 RuntimeStore/配置 owner 比较，Settings、服务选择、MCP 服务读取和执行入口不能各自检测 Node。保存配置时的真实 Bundle schema/validate 调用以及实际 Setup & Start 测试 MUST 保留；读取历史资格不得再次执行它们。确认的相关执行输入改变时只使相应 Service 资格不再适用，不自动启动测试。

#### Scenario: 已通过项目从新分支启动 Change

- **WHEN** 当前 Service 配置和 Node 基础已通过测试，Change 使用不同分支或更新后的依赖材料
- **THEN** 系统不因资格分支或材料不同拒绝启动，并在实际 Workspace 执行准备和启动

#### Scenario: 配置或执行基础发生变化

- **WHEN** Service 定义或 Node 基础与已通过测试不同
- **THEN** 系统不将历史结果展示为当前配置已通过，并要求当前配置具备有效资格

#### Scenario: 历史通过但本次启动失败

- **WHEN** 已具有项目接入资格的 Service 在当前 Attempt 的 Setup 或启动中失败
- **THEN** 系统记录对应步骤失败及诊断，不将该次运行标记为 Ready，并保留受管恢复路径

### Requirement: Service 创建与写入使用所属 Bundle 的完整配置合约

Core SHALL 持有版本化 Service 外壳、配置修订、Bundle 身份与不透明配置。Host 以同一 Bundle 校验 Human 或 Agent 的提交并返回实际写入结果。

#### Scenario: Human 或 Agent 创建 Service

- **WHEN** 提交 Bundle 配置
- **THEN** Host SHALL 使用所选 Bundle 校验并原子保存配置外壳，不解释技术专属字段

#### Scenario: Service 写入返回本次结果

- **WHEN** 创建、更新、删除或依赖修改已经完成权威提交
- **THEN** 工具 SHALL 返回实际受影响身份、修订及适用的配置或依赖结果，SHALL 不为包装成功回执再次读取全量目录或全部 Bundle 模板
- **AND** 读取投影或传输失败 SHALL 保留已知提交事实与未知范围；Agent SHALL 沿原身份回读，SHALL NOT 将已提交写入当作未发生而盲目重做

#### Scenario: 精简读取不降低写入条件

- **WHEN** Agent 根据目录或所选详情创建、更新、删除或改变依赖
- **THEN** 原精确 Human 意图、Project 范围、配置校验、expectedRevision、依赖有效性和持久提交边界 SHALL 按对应操作继续生效
- **AND** 过期修订或无效配置 SHALL 拒绝且不部分写入；重新读取后 SHALL 仍需以当前准确意图提交

### Requirement: Agent 按需读取 Project Service 目录与完整配置

Host SHALL 提供简明 Project 目录，按所选 Service 或 Bundle 读取完整配置契约。

#### Scenario: Agent 检查现有 Service

- **WHEN** Agent 准备提出、创建、更新或删除 Service
- **THEN** Agent SHALL 先通过专用 list 工具读取当前 Project Service Catalog
- **AND** list SHALL 默认返回当前权威 Service 与可用 Bundle 的简明目录；按精确 serviceId 或 bundleId 请求时 SHALL 返回所选完整配置或配置契约，不把操作说明伪装为 Project 数据

#### Scenario: 读取目录不执行全部 Bundle 描述查询

- **WHEN** Agent 只请求当前 Project 的 Service 目录
- **THEN** 系统 SHALL 返回 Service 身份、名称、修订、Bundle 关联、依赖与已记录可用性等选择所需事实，SHALL 不为此逐个执行全部 Bundle 的模板和 schema 获取
- **AND** 未知或不可用事实 SHALL 明确保留，不用空数组或默认可用替代

#### Scenario: 按需读取完整配置契约

- **WHEN** Agent 按当前目录选择一个 serviceId 或一个 bundleId
- **THEN** 系统 SHALL 仅返回所选 Service 的当前完整配置与修订及其 Bundle 契约，或所选 Bundle 的模板与配置 schema
- **AND** 同时指定两个目标、未知目标或越 Project 目标 SHALL 拒绝；目标 Bundle 描述失败 SHALL 保留已读 Service 事实与具体诊断，不伪造可用配置

### Requirement: Service 以独立运行对象的生命周期选择类型

Agent SHALL 按可独立启动、就绪、失败与恢复的运行对象分别提出 Service，并按其产品表面与能力合约选择类型；当前类型无法表达的独立运行对象 SHALL 报告 Human 决策。

#### Scenario: Agent 判定 Service Type

- **WHEN** Agent 根据 Project 材料为一个独立可启动、停止、就绪和恢复的运行对象提出 Service 配置
- **THEN** `web` SHALL 表示以浏览器页面为主要产品表面的独立运行对象，`backend` SHALL 表示以 API、协议、任务或数据能力为主要产品合约且没有独立受治理界面的运行对象，`tauri` SHALL 表示以 Tauri 本机进程和原生窗口为治理表面的桌面运行对象
- **AND** Tauri 内部 WebView、Web 应用内部 API 或其他没有独立生命周期的子实现 SHALL NOT 单独形成另一个 Service

#### Scenario: Project 包含多个独立运行对象

- **WHEN** Web、Backend、Tauri 或其他运行对象分别拥有独立启动、就绪、失败与恢复边界，并可能被 Change 独立选择
- **THEN** Agent SHALL 为每个独立运行对象提出不同 Service 并表达其依赖
- **AND** SHALL NOT 仅因多个实现位于同一仓库而合并其运行身份

#### Scenario: 当前 Type 无法表达运行对象

- **WHEN** Agent 发现 Electron、Android、iOS 或其他当前 Service Type 未表达的独立运行对象
- **THEN** Agent SHALL 报告当前类型边界并等待 Human 决策
- **AND** SHALL NOT 将其静默映射为 `web`、`backend` 或 `tauri`

### Requirement: Bundle 提供可判定的配置描述

安装的 Bundle SHALL 提供受限的版本化配置描述与 JSON Schema draft-07，Host 负责解释。描述缺失或不兼容时返回该 Bundle 的真实错误。

#### Scenario: Description is unsupported or malformed

- **WHEN** 所选 Bundle 的描述缺失、畸形或协议不受支持
- **THEN** Host SHALL 返回诊断并阻止无效配置写入；其他可用 Bundle 仍能独立读取。

### Requirement: Service 保存回执独立于目录刷新

Host SHALL 返回保存的身份与 revision。后续列表读取失败必须保留已知提交事实。

#### Scenario: 保存成功并发列表更新

- **WHEN** 保存已提交而列表刷新失败或返回较早的数据
- **THEN** 保存命令 SHALL 返回本次提交的身份与 revision，后续读取按该身份恢复。

### Requirement: Tauri 二进制路径配置退出执行合约

新 Bundle SHALL 拒绝含 applicationBinaryPath 的配置或启动请求，要求重新创建配置，不自动迁移、兼容读取或静默忽略。模板及编辑器 SHALL 仅生成新配置。变更 SHALL 经新 Bundle 版本和既有签名安装边界交付，不覆盖已冻结版本。

#### Scenario: Human 或 Agent 提交旧路径字段

- **WHEN** 配置保存、校验或启动请求仍包含 applicationBinaryPath
- **THEN** Bundle SHALL 在执行前明确拒绝并说明字段已移除；不得启动服务

#### Scenario: 使用新 Bundle 模板

- **WHEN** Human 或 Agent 取得模板并提交配置
- **THEN** SHALL 不需要应用二进制路径；签名包 SHALL 包含身份发现运行材料并可通过既有升级入口安装

### Requirement: Service 选择探测返回明确结果

Service 选择命令 SHALL 在阻塞任务边界运行同步 Provider 与 Bundle 探测，SHALL NOT 在异步执行线程嵌套启动运行时。探测失败 SHALL 返回命令失败并保持原选择。

#### Scenario: 异步选择原生 Service

- **WHEN** Human 勾选需要 Xcode 检查的 Tauri Service
- **THEN** 同步探测 SHALL 正常完成或返回失败，不能使 IPC 永久等待

### Requirement: Bundle 环境变量使用逐行配置

Bundle SHALL 将 environment 保存为 .env 文本，编辑校验和运行读取使用同一解析器；支持 KEY=VALUE、空行、注释、export 和单双引号，拒绝非法行及重复键，不执行 Shell 或任意插值。依赖值使用 ${services.SERVICE_ID.url|host|port}，只能读取已声明且 ready 的依赖。

#### Scenario: 编辑并执行环境变量

- **WHEN** Human 保存环境变量并执行服务
- **THEN** native、container、tauri SHALL 从相同文本解析相同值并保留等号、空值和引号内注释字符；非法文本及旧 JSON 对象拒绝，修正后可显式重试。

#### Scenario: 安装组件编辑器版本过旧

- **WHEN** 已安装的 Bundle 缺少受支持的 schema 或描述
- **THEN** Host SHALL 返回配置协议不兼容及更新操作；不改写已保存的服务。

### Requirement: Schema and Bundle validation share configuration authority

Bundle SHALL 用同一 Schema 检查公共数据约束并执行技术专属校验。Host 保留 revision、冻结与持久提交边界。

#### Scenario: Human or Agent submits invalid configuration

- **WHEN** 配置不满足必填、类型、范围、环境语法或技术约束
- **THEN** 相同保存边界 SHALL 拒绝该配置并保留原持久 Service 数据和校验原因。

#### Scenario: Agent discovers configuration requirements

- **WHEN** an Agent requests one Service or Bundle through the existing Service catalog tool
- **THEN** the selected installed Bundle's data schema and templates SHALL be available through that read-only route without exposing UI descriptions or translations to the Agent. A directory-only request SHALL NOT fetch all Bundle descriptions
- **AND** Agent create/update SHALL use the same Bundle validation and Host save boundary without supplying UI state

#### Scenario: One installed Bundle cannot describe configuration

- **WHEN** reading the selected Bundle's contract fails or its configuration material is incompatible
- **THEN** the tool SHALL report the affected Bundle and its diagnostic and preserve any selected Service facts already read. Other directory entries SHALL remain independently readable
- **AND** installing a compatible Bundle and explicitly refreshing SHALL restore discovery without automatic save, run or migration

### Requirement: Retired Bundle editor paths are removed

The shipped web and tauri Bundles and Host SHALL remove editor HTML, iframe editing and save-message bridge paths. Existing opaque data and frozen runtime identity SHALL retain their existing authority.

#### Scenario: Old editor protocol is requested

- **WHEN** a caller requests the retired editor action or provides its response
- **THEN** it SHALL be explicitly rejected
- **AND** no compatibility rendering or implicit configuration migration SHALL occur

#### Scenario: Packaged Bundle validates without development dependencies

- **WHEN** either staged Bundle schema or validate action runs outside the source checkout
- **THEN** its declared fields and authoritative validation SHALL work using only packaged materials
