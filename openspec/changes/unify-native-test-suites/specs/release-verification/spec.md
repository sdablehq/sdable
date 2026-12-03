## MODIFIED Requirements

### Requirement: Release 验证将行为绑定到执行

系统 SHALL 将可执行的 Test Definition 绑定到 OpenSpec Scenario 或明确的基础工程策略，且不得将测试命令或 Reporter 数据视为产品行为权威。产品行为测试 SHALL 采用证明 Scenario 可观察结果所需的最小集合；仅冻结源码字节、调用写法、私有结构、非契约字段或重复证明同一事实的断言 SHALL 删除，不得为保留断言倒造 Scenario 或绑定宽泛名称。编译、类型检查和构建 SHALL 保留，本地完整 Core、Host 套件与前端构建 SHALL 分别通过单一 Catalog 入口执行。独立 live 路径只有在明确的非 JavaScript 运行时边界需要时 MAY 保留自身准备，并 SHALL 复用既有材料 owner；普通 JS/TS 用例 SHALL 使用 Vitest 初始化与执行生命周期。

#### Scenario: Test Definition 覆盖产品 Scenario

- **WHEN** Test Definition 声明覆盖某个 OpenSpec Scenario
- **THEN** Coverage Binding SHALL 标识 capability、Requirement 和 Scenario，并有实际执行行为与可观察断言支撑
- **AND** 执行结果 SHALL 保留 Git Revision 和适用的 Artifact Basis；删除实现形状断言时 SHALL 同时清理其旧绑定，未证明部分 SHALL 保持可见，SHALL NOT 把组级执行冒充逐场景通过

#### Scenario: 工程检查没有产品 Scenario

- **WHEN** 检查约束编译、类型、构建、正式产物隔离或明确的基础工程策略
- **THEN** 检查 SHALL 明确引用该工程策略，且成本与具体失败后果相称
- **AND** SHALL NOT 创建虚构的 OpenSpec Scenario，或用工程策略保留可变源码/私有结构冻结与重复验证
- **AND** 接口检查 SHALL 验证当前调用与所属契约相容，SHALL NOT 推断所有 Host 注册都必须由前端消费；生产调用边界 lint SHALL 针对生产目标，测试目标 SHALL 通过其原生编译和行为验证

### Requirement: 执行配置独立于测试集范围

系统 SHALL 保留显式允许能力、资源限制、总时限、重复次数与失败策略。Vitest SHALL 拥有 JS/TS 并发、重复执行、失败停止、初始化与清理；Cargo/nextest SHALL 拥有 Rust 的相同原生责任。跨运行时入口 SHALL 顺序调用选定套件，不维护第二个并发资源调度器或复用其他套件的执行结果。外层 SHALL 仅承担材料冻结、外部能力准入、进程边界及本地证据记录。

#### Scenario: 预算与能力限制执行

- **WHEN** 用户限制执行能力或资源预算
- **THEN** 外层 SHALL 记录不可满足的套件，串行调用可执行套件，并向原生框架传递并发限制
- **AND** 框架 SHALL 调度实际用例，外层 SHALL NOT 再维护活动队列、资源预留或测试结果复用

#### Scenario: 增加强度与改变失败策略

- **WHEN** 用户增加重复次数或选择遇到失败继续/停止
- **THEN** Vitest SHALL 使用 repeats/bail，nextest SHALL 使用 stress-count/fail-fast；普通外部命令没有原生重复能力时 MAY 在既有进程边界顺序重复
- **AND** 结果 SHALL 保留框架实际粒度；Vitest 聚合重复结果 SHALL NOT 伪造独立 attempt，任一次重复失败 SHALL 保持失败

#### Scenario: 取消或总时限耗尽

- **WHEN** 用户取消或 Run 达到所选总时限
- **THEN** 外层 SHALL 停止后续套件，并通知正在执行的框架取消；框架 SHALL 执行所属清理，进程边界 SHALL 收束未退出子进程并保留真实取消或超时结果

### Requirement: Coverage 与 OpenSpec 保持同步

系统 SHALL 保留场景与维护基线差异、关联与缺口，用于说明测试的证明范围。当前测试活动 SHALL 以已选定用例的真实执行结果判定成败，不要求覆盖全部 OpenSpec Scenario。Coverage SHALL NOT 促使新增无当前功能意义的用例，也 SHALL NOT 把套件通过解释为全部 Scenario 已证明。

#### Scenario: Scenario 被添加或修改

- **WHEN** 当前场景或父 Requirement 文本与维护基线不同
- **THEN** 相应场景 SHALL 显示有改动，旧证据 SHALL NOT 被视为新行为已验证
- **AND** 该差异 SHALL NOT 将已选用例的实际通过改写为失败

#### Scenario: Test Definition 引用了已移除的行为

- **WHEN** 场景被移除或标题地址变化
- **THEN** 工作台 SHALL 展示旧关联待维护，SHALL NOT 自动改绑或推断历史证据适用

#### Scenario: 当前 Scenario 没有 Test Definition

- **WHEN** 当前场景没有测试或仅有不可执行定义
- **THEN** 目录 SHALL 显示缺口，但缺口 SHALL NOT 阻止其他已选用例形成真实通过结果
- **AND** 没有选中任何可执行用例 SHALL NOT 宣称测试通过；已选用例通过 SHALL NOT 表示场景全覆盖

### Requirement: 测试集定义验证范围
系统 SHALL 将测试集作为可保存的验证范围，支持按 Spec、Requirement、Scenario、用例及可用标签/能力查询。fast 和 full SHALL 仅为可编辑预置，不构成唯一合法集合或固定强度。新源码 Catalog SHALL 明确拒绝旧 Gate 配置。

#### Scenario: 使用和修改预置
- **WHEN** 用户使用初始 fast 或 full
- **THEN** fast SHALL 初始选择源码单元、轻量契约与静态检查范围，允许小型合成 fixture 的独立编译，SHALL NOT 初始选择完整 Core/Host 工作空间的编译、完整产品交付物的构建、消费或端到端验收；需要真实 Core/Host 编译的类型边界契约 SHALL 保留在 full，full SHALL 初始选择当前首发支持范围，暂缓功能 SHALL 排除
- **AND** 用户 SHALL 能修改范围和创建自定义测试集，执行语义 SHALL NOT 从名字推断

#### Scenario: 通过稳定命令执行测试集
- **WHEN** 用户运行仓库命令 `pnpm test:fast` 或 `pnpm test:full`
- **THEN** 命令 SHALL 分别选择当前 Catalog 的 fast 或 full 测试集，并复用同一 Runner 的预检、冻结、执行与结果记录
- **AND** 支持的执行参数 SHALL 传递到 Runner，执行失败 SHALL 返回失败退出码；调用者无需依赖 Runner 源文件路径
- **AND** 命令 SHALL NOT 固定测试集成员或从名称追加预算、重试与失败策略；后续编辑的测试集范围 SHALL 仍然生效

#### Scenario: 测试集按层级级联选择
- **WHEN** 用户编辑测试集的行为范围
- **THEN** 界面 SHALL 按 Spec、Requirement、Scenario 级联组织，上层选择或取消 SHALL 一致作用于对应子级
- **AND** 当前选中范围、执行预览与实际解析成员 SHALL 一致；清空选择 SHALL NOT 静默变成全部范围
- **AND** 用户 SHALL 能同时选择产品场景与没有产品场景关联的工程检查，两者 SHALL 合并成真实执行范围；显式空场景或仅含空工程选择的范围 SHALL 保持为空
- **AND** 待维护、不可用等子级异常 SHALL 汇总到父级和测试集入口

#### Scenario: 按行为保存范围
- **WHEN** 用户选择 Spec、Requirement 或 Scenario 条件并保存测试集
- **THEN** 工具 SHALL 在运行时解析当前成员并冻结实际场景与用例列表
- **AND** 没有命中用例 SHALL 显式呈现且不得声称测试通过；未覆盖场景 SHALL 保持缺口身份，但 SHALL NOT 改写已选用例的执行结果
- **AND** 并发保存冲突后，载入最新版本 SHALL 保留尚未提交的本地编辑供用户核对，并使用新的 revision 重试；界面 SHALL NOT 静默覆盖草稿

## ADDED Requirements

### Requirement: 当前功能测试使用原生框架与统一初始化

JS/TS 测试 SHALL 使用 Vitest 原生测试注册、发现、生命周期、筛选与结果。测试 SHALL 只证明当前支持功能；历史事故本身和受支持流程不能产生的状态 SHALL NOT 成为保留测试的理由。初始化 SHALL 统一准备选中套件使用的材料、服务和公共夹具，后续场景 SHALL 消费准备结果而非重复准备。需要不同运行时的测试 SHALL 明确 Vitest 不能承担的边界，沿既有驱动执行并保留真实结果。

#### Scenario: 定向或完整运行使用相同测试定义

- **WHEN** 用户运行完整套件或选择 project、文件、用例
- **THEN** 系统 SHALL 使用相同原生发现与测试源码，同一测试 SHALL NOT 因多个 Scenario 关联重复执行
- **AND** 旧独立 JS/TS runner 和历史专用恢复入口 SHALL 不再可达，历史结果 SHALL 保持只读

#### Scenario: 初始化完成后场景消费资源

- **WHEN** 当前选择需要浏览器、应用材料或公共服务
- **THEN** 统一初始化 SHALL 准备所需资源并提供消费引用，场景 SHALL 不自行安装工具、重建公共应用或重建相同公共夹具
- **AND** 测试数据 SHALL 保持隔离；测试所验证的启动、停止、故障与恢复操作 SHALL 正常执行

#### Scenario: 初始化失败保留真实失败

- **WHEN** 资源准备失败或执行被取消
- **THEN** 系统 SHALL 保留准备或取消事实、清理所属资源，不执行依赖缺失资源的测试或借用历史成功结果

#### Scenario: 非 JavaScript 运行时保持明确边界

- **WHEN** 验证必须执行 Rust 原生测试、macOS 主线程 Host 或外部 Agent
- **THEN** 系统 SHALL 说明运行时边界并使用相应原生驱动，公共准备及 Run 结果 SHALL 保持统一，不能仅以既有脚本存在作为例外依据

### Requirement: 测试库仅保留当前功能的一层验证

测试库 SHALL 适宜公开，仅包含当前功能有实际意义的场景。测试 SHALL NOT 测试另一套测试、冻结代码写法或为过去的错误实现保留专用防回归机制。首发暂缓功能的测试 MAY 保留，但 SHALL 排除出 fast/full；历史施工轮次标记 SHALL 移除。数据迁移测试与版本压缩由独立工作负责，本次整理 SHALL NOT 修改迁移测试、真实数据或生产版本编号。

#### Scenario: 清理过期和重复证明

- **WHEN** 整理测试库
- **THEN** 系统 SHALL 删除元测试、实现形状断言、无当前消费者的夹具及无当前功能意义的旧格式专用测试（迁移测试除外），清理对应测试接线与覆盖声明
- **AND** 同一当前功能的相同事实 SHALL 只验证一次，删除后的未验证范围 SHALL 如实记录
- **AND** fast/full SHALL 在实际用例选择中排除首发暂缓行为；混合文件中的首发功能 SHALL 保有独立用例

#### Scenario: 成熟工具拥有测试执行语义

- **WHEN** 测试需要初始化、生命周期、浏览器、进程或状态驱动
- **THEN** 测试 SHALL 优先使用 Vitest、Playwright、Cargo/nextest 等成熟框架或工具，统一准备、统一格式、统一运行
- **AND** 已有框架或真实 React 能接管的 Hook 状态、effect、更新与卸载 SHALL 直接交由其执行；SHALL NOT 因自研比例已低于上限而保留手写 Hook 调度，首发暂缓套件亦遵循此规则
- **AND** 所有可由已采用成熟框架接管的测试装配 SHALL 接入该框架；确需保留的原生边界 SHALL 说明生产者、消费者、生命周期与不可替代原因；普通数据输入与标准框架 fixture 声明 SHALL NOT 计为自研执行支架，整改 SHALL NOT 以比例作为完成依据

### Requirement: 业务编译独立于测试库

业务源码与正式构建 SHALL NOT 反向引用 quality。业务契约、生成器及发布必要检查 SHALL 由业务或构建 owner 拥有，quality MAY 消费它们。

#### Scenario: 测试目录不参与业务构建

- **WHEN** quality 目录不可用
- **THEN** 业务类型检查、前端构建和正常 Host 编译 SHALL 仍可完成，不加载测试源码、夹具或测试依赖
- **AND** 测试专用入口 SHALL 由测试侧显式启动，不进入正常业务启动依赖链
