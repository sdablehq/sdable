# release-verification/run Specification

## Purpose

定义一次本地测试 Run 如何冻结所选版本及资源、监督执行与清理，并据其真实结果重建可追溯的历史视图和报告。

## Requirements

### Requirement: Test Run 保持持久且以本地记录为权威

系统 SHALL 持久化本地 Run 摘要、仅追加的有序事件流和原始步骤输出，并支持投影为开源 Allure 本地报告。报告 SHALL 仅表示指定 Run 的结果，不得反向修改测试定义、Coverage、Plan 或 outcome。

#### Scenario: ReportPortal 已配置

- **WHEN** 新测试入口检测到已移除的 ReportPortal 配置
- **THEN** 系统 SHALL 明确报告该配置已失效并要求移除，不得发起 ReportPortal 请求或静默回退

#### Scenario: Allure 本地报告已生成

- **WHEN** 受治理的 Test Plan 已产生本地 Run，并成功生成该 Run 的 Allure 报告
- **THEN** 报告 SHALL 展示该 Run 的真实结果、步骤、时间和可用附件
- **AND** 本地 Run 记录 SHALL 继续作为最终结果的权威来源，生成报告 SHALL NOT 被视为又执行了一次测试

#### Scenario: Reporter 不可用

- **WHEN** Allure 投影或报告生成失败
- **THEN** 系统 SHALL 保留本地 Run 并记录报告能力限制，不得改写底层测试结果
- **AND** 显式请求生成报告的命令 SHALL 返回生成失败，不得展示另一 Run 的旧成功报告冒充本次结果

#### Scenario: 首版运行和历史开发记录

- **WHEN** 新建测试 Run 后从空报告目录重建，或选择开发期 Run
- **THEN** 新事件与摘要 SHALL 以当前正式格式回读并重建同一结果；开发期记录 SHALL 按过期处理并保留原件。

### Requirement: 执行配置独立于测试集范围
系统 SHALL 通过产品表单配置允许能力、并发和资源预算、总时限、重复次数与失败策略，且这些参数 SHALL 实际约束执行并写入 Run。

#### Scenario: 预算与能力限制执行
- **WHEN** 用户限制执行能力或资源预算
- **THEN** Runner SHALL 依据这些限制调度并保留被排除或不可满足的执行事实
- **AND** SHALL NOT 将未执行部分计作通过

#### Scenario: 增加强度与改变失败策略
- **WHEN** 用户增加重复次数或选择遇到失败继续/停止
- **THEN** Runner SHALL 执行独立 attempts 并遵从所选失败策略
- **AND** SHALL NOT 复用旧 attempt 的通过结果或从测试集名字覆盖用户选择

#### Scenario: 取消或总时限耗尽
- **WHEN** 用户取消或 Run 达到所选总时限
- **THEN** Runner SHALL 停止排队和活动执行并保留取消/超时及清理结果

### Requirement: Run Evidence 标识其验证基础
系统 SHALL 记录 Run 的实际测试集范围、所选定义、场景版本、Catalog/Spec/Scope Digest、Git 与材料基础及执行选项。结果展示 SHALL 区分测试关联、可执行性和已执行证据，不得推断原子 Scenario 已被逐一证明。

#### Scenario: 受治理的 Run 开始
- **WHEN** 任意测试集或选定范围开始执行
- **THEN** Run SHALL 冻结该次实际成员、场景依据和预算/能力/强度设置
- **AND** 后续修改测试集或 Scenario SHALL NOT 改写该 Run 的历史内容

#### Scenario: 执行结果逐层展示异常
- **WHEN** 用户浏览 Run 或其 Spec、Requirement、Scenario、测试与原子执行明细
- **THEN** 界面 SHALL 按真实冻结关联级联展示，并把失败、超时、取消、未执行及不完整冒泡到其所有父级
- **AND** 共享用例 SHALL 保留真实执行身份，不因多个关联而复制通过计数；历史层级 SHALL 使用 Run 快照而不是当前目录重写
- **AND** 未绑定产品场景的工程检查 SHALL 有独立可见入口，不丢失失败或诊断
- **AND** 切换 Run 时，界面内容和取消、重跑、报告操作 SHALL 始终对应同一所选 Run；旧请求响应 SHALL NOT 替换新选择

#### Scenario: 场景查看验证结果
- **WHEN** 用户查看当前场景的执行证据
- **THEN** 工作台 SHALL 显示对应 Run 的真实粒度、结果与依据
- **AND** 旧版本、缺少证明、失败、未执行和不完整 SHALL NOT 显示为当前版本已通过
- **AND** 当前定义与冻结定义 SHALL 按同一执行范围比较。一个 Definition 的通过关联到多个 Scenario 时，目录汇总 SHALL NOT 按关联行数计为已验证的 Scenario 数量

### Requirement: 本地报告可独立重建且不混淆执行粒度

系统 SHALL 支持在本地工具已安装配置完成后，无需外部账号或上传即可为指定已结束 Run 生成并查看报告。报告 SHALL 保留真实执行粒度、稳定身份与多对多 Coverage 关联，并 SHALL 将不完整执行与成功区分。

#### Scenario: 不重跑测试即可重建报告

- **WHEN** 用户为已结束且材料完整的 Run 再次生成本地报告
- **THEN** 系统 SHALL 从该 Run 的本地记录生成报告，不重新启动被测程序或测试步骤
- **AND** SHALL 保持原 Run 结果不变，同一 Run 的重复生成不得被记成新 attempt 或重复历史执行

#### Scenario: 同一 Run 并发重建报告

- **WHEN** 多个进程为同一 Test Run 重建 Allure 报告
- **THEN** 报告操作 SHALL 持有相同稳定 writer lease，完整覆盖读取 Run、生成与发布诊断状态
- **AND** 争用失败或提交结果未确定 SHALL NOT 通过另一次失败状态写入覆盖其他请求的结果；Run 的测试结果 SHALL 保持原值

#### Scenario: 聚合结果不伪装原子用例

- **WHEN** 一个 Test Definition 只有命令组与步骤结果，没有框架提供的独立 Case 结果
- **THEN** 报告 SHALL 明确展示 Definition/step 粒度，不得生成虚构 Case 或推断每个关联 Scenario 已被独立证明
- **AND** 多个 Coverage 关联 SHALL 指向同一次执行结果，不得复制通过数量

#### Scenario: 执行记录不完整

- **WHEN** Run 或步骤缺少可证明的终态，或附件无法读取
- **THEN** 报告 SHALL 显式表示不完整执行或附件限制，不得将其视为通过或复用旧结果填补

#### Scenario: 报告附件超出允许边界

- **WHEN** 投影附件越出允许的 Run 文件边界、含已识别敏感字段或超出已声明的预算
- **THEN** 系统 SHALL 拒绝越界附件，按声明规则脱敏或限制内容，并显式记录处理结果
- **AND** SHALL NOT 通过隐藏展示字段代替敏感数据处理，也不得默认上传报告

### Requirement: ReportPortal 运行入口被完整移除

系统 SHALL 移除 ReportPortal 的运行入口、网络 Reporter 与活跃配置契约，SHALL NOT 保留兼容读取、双写或静默回退。历史 Run 和归档规范 SHALL 保持历史记录身份，不转成活跃配置。

#### Scenario: 正常运行只产生本地报告投影

- **WHEN** 用户在没有旧配置的环境执行测试并生成报告
- **THEN** 系统 SHALL 只使用本地 Run 与 Allure 路径，不要求 ReportPortal、TestOps 或云存储凭据

### Requirement: 执行冻结材料并保留真实原子结果

系统 SHALL 冻结选定定义、Spec/补充合约、代码和适用产物依据，并由唯一协调者持久化 Run 状态和原子结果。历史结果 SHALL 不随后续编辑变化。选定 Definition SHALL 显式选择外部材料 owner；owner SHALL 在冻结前交付所支持可冻结材料的完整闭包与序列化消费描述；用户安装工具、认证会话与远程端点 SHALL 明确作为未冻结外部能力记录，工具文件身份 SHALL 可核对，不以单文件摘要声称完整安装闭包已冻结，执行器 SHALL 仅消费本次冻结描述。

#### Scenario: 运行期间继续编辑

- **WHEN** 已开始运行后仓库定义或代码发生修改
- **THEN** 已开始的运行 SHALL 使用冻结材料
- **AND** 历史报告 SHALL 使用原快照和原结果
- **AND** 派生构建缓存 SHALL NOT 使执行依赖原工作区或其他 Run 的可变构建输出
- **AND** 原生验收 SHALL 为每次执行创建独立临时目录，并拒绝复用旧临时目录的配置，以保留既有来源和证据
- **AND** Runner SHALL 为每次实际 execution 分配独立 canonical 测试临时根，经标准临时目录环境变量传给子进程；显式分配基目录配置无效或分配失败时 SHALL 明确失败，不静默回退

#### Scenario: 关联与执行状态分离

- **WHEN** 用例有多个行为关联或执行缺失、失败、跳过、未实现、超时、中断、环境不可用
- **THEN** 系统 SHALL 保留这些事实并与通过区分，不得按关联复制数量或复用旧通过结果
- **AND** 原生、真实 Agent、升级恢复与机械能力 SHALL 使用同一接入和结果合约，明确各自证明边界

#### Scenario: 外部材料由显式 owner 交付

- **WHEN** Definition 需要受支持外部材料
- **THEN** Catalog SHALL 用平面 materialInputs 选择 owner，由 owner 负责支持材料的完整消费闭包；toolchain、浏览器与固定上游发行的 Tilt 测试输入可受控准备，App、Host、Preview 与 OpenSpec 产品输入 SHALL 由既有构建 owner 预先产出，质量 owner SHALL 仅验证、快照、冻结并描述所测字节，不在测试 Run 中自动构建完整产品；未冻结外部能力 SHALL 仅登记选定消费者所需文件身份与限制，不复制凭据或推断安装目录闭包
- **AND** 冻结器 SHALL 验证并冻结 owner 材料与消费描述，执行器不得另按 cwd、env 后缀或命令名选择同一材料
- **AND** 预置产品输入缺失或不完整 SHALL 明确不可用，不静默构建或回退；快照 SHALL NOT 推断已有输入由当前源码构建
- **AND** 独立原生 live 验收可保留既有隔离 test App 构造生命周期，并归入初始 full；该路径 SHALL 明示尚未迁移为消费预发布 App，不声称复用同一 release artifact
- **AND** 旧版 Catalog 可执行配置 SHALL 明确拒绝，无自动转换或静默兼容

#### Scenario: 上游 Tilt 作为测试输入供给

- **WHEN** 选定 Definition 需要真实 Tilt 材料验证 notices 等消费行为
- **THEN** 系统 SHALL 由显式 Tilt owner 按已有上游发行声明取得并验证固定版本、平台与摘要的原始归档及所需二进制，作为执行条件冻结；SHALL NOT 编译或重新打包 Tilt 本体，也不得要求 Sdable 的签名 Catalog、完整 App 或发布输出预先存在
- **AND** 上游身份与获取规则 SHALL 在最近的 Tilt 责任边界复用，签名 Catalog 的生成与验证仍由其发布 owner 和相应用例负责
- **AND** 正式执行 SHALL 仅消费本次冻结描述；独立测试准备 SHALL 复用同一 owner，缺少冻结描述不得回源、借用旧 staged Catalog 或静默跳过
- **AND** 输入供给失败 SHALL 只影响声明该 owner 的 Definition；notices 等被测消费校验失败 SHALL 保留为实际测试失败，不得在准备阶段代替被测行为或转为环境不可用

#### Scenario: 供给失败与整轮取消

- **WHEN** 材料缺失、版本错误、准备失败，或 Run 在准备期间取消/超过预算
- **THEN** owner 不可用 SHALL 仅令依赖它的定义 environment-unavailable，其他定义可继续
- **AND** 取消/超时 SHALL 保留真实终态并终止所属进程，不得映射为环境缺失
- **AND** 正式 Run 冻结描述缺材料 SHALL 明确失败，不回源准备或用旧配置兜底

#### Scenario: 准备期间来源变化

- **WHEN** owner 准备期间源码、Catalog 或相关来源变化
- **THEN** 系统 SHALL 拒绝混合来源冻结材料并保留失败原因

#### Scenario: 历史结果只读无需重新供给

- **WHEN** 用户读取历史 Run
- **THEN** 系统 SHALL 只读历史快照与结果，不调用当前 owner，不要求历史定义具备当前执行字段
- **AND** 历史 producer、fixture 与记录身份 SHALL 保持原字节，不转为当前可执行配置

### Requirement: 统一预算驱动并行执行与资源隔离

系统 SHALL 使用成熟执行器的进程或 worker 并行，由顶层分配 CPU、内存、构建、桌面和 Provider 预算。执行能力 SHALL 声明资源与隔离需求；UI SHALL 只投影协调者状态。

#### Scenario: 资源等待与取消

- **WHEN** 运行等待资源、取消或超过超时
- **THEN** Run SHALL 保留排队、等待、执行、取消/超时和清理事实，并终止所属子进程
- **AND** 桌面焦点、共享构建、Provider 并发 SHALL 遵守资源合约，隔离 App Data、Git 项目、端口和输出
- **AND** 原生清理 SHALL 使用该 execution 的临时根验证 runtimeRoot 归属；普通 scratch SHALL 仅在所属进程组和登记原生资源停止确认后回收，原生验收证据及清理未确认的临时根 SHALL 保留并记录位置与原因，不扫描或复用历史残留

#### Scenario: 升级恢复与并行对照

- **WHEN** 同一升级副本经历中断恢复或相同材料用于串并行对照
- **THEN** 同一副本 SHALL 按生命周期串行，不同副本可并行
- **AND** 系统 SHALL 分别报告构建、准备、资源等待、执行、清理、报告耗时及结果完整性，不得去重有意可靠性重复或以重试掩盖失败
