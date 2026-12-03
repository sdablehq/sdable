# release-verification/catalog Specification

## Purpose

定义测试 Catalog 如何以 OpenSpec 行为或工程策略为依据保存可维护的执行范围、处理并发编辑并发布同一 revision 的材料。

## Requirements

### Requirement: Release 验证将行为绑定到执行

系统 SHALL 将可执行的 Test Definition 绑定到 OpenSpec Scenario 或明确的基础工程策略，且不得将测试命令或 Reporter 数据视为产品行为权威。产品行为测试 SHALL 采用证明 Scenario 可观察结果所需的最小集合；仅冻结源码字节、调用写法、私有结构、非契约字段或重复证明同一事实的断言 SHALL 删除，不得为保留断言倒造 Scenario 或绑定宽泛名称。编译、类型检查和构建 SHALL 保留，本地完整 Core、Host 套件与前端构建 SHALL 分别通过单一 Catalog 入口执行；独立 live 路径 MAY 保留自身环境准备。

#### Scenario: Test Definition 覆盖产品 Scenario

- **WHEN** Test Definition 声明覆盖某个 OpenSpec Scenario
- **THEN** Coverage Binding SHALL 标识 capability、Requirement 和 Scenario，并有实际执行行为与可观察断言支撑
- **AND** 执行结果 SHALL 保留 Git Revision 和适用的 Artifact Basis；删除实现形状断言时 SHALL 同时清理其旧绑定，未证明部分 SHALL 保持可见，SHALL NOT 把组级执行冒充逐场景通过

#### Scenario: 工程检查没有产品 Scenario

- **WHEN** 检查约束编译、类型、构建、正式产物隔离或明确的基础工程策略
- **THEN** 检查 SHALL 明确引用该工程策略，且成本与具体失败后果相称
- **AND** SHALL NOT 创建虚构的 OpenSpec Scenario，或用工程策略保留可变源码/私有结构冻结与重复验证

### Requirement: 测试集定义验证范围
系统 SHALL 将测试集作为可保存的验证范围，支持按 Spec、Requirement、Scenario、用例及可用标签/能力查询。fast 和 full SHALL 仅为可编辑预置，不构成唯一合法集合或固定强度。新源码 Catalog SHALL 明确拒绝旧 Gate 配置。

#### Scenario: 使用和修改预置
- **WHEN** 用户使用初始 fast 或 full
- **THEN** fast SHALL 初始选择源码单元、轻量契约与静态检查范围，允许小型合成 fixture 的独立编译，SHALL NOT 初始选择完整 Core/Host 工作空间的编译、完整产品交付物的构建、消费或端到端验收；需要真实 Core/Host 编译的类型边界契约 SHALL 保留在 full，full SHALL 初始选择全部范围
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
- **AND** 没有命中用例或存在未覆盖场景 SHALL 显式呈现，不得显示为验证通过
- **AND** 并发保存冲突后，载入最新版本 SHALL 保留尚未提交的本地编辑供用户核对，并使用新的 revision 重试；界面 SHALL NOT 静默覆盖草稿

#### Scenario: 首版测试集加载正式目录

- **WHEN** 工作台或 Runner 打开首版测试目录
- **THEN** 两者 SHALL 按同一正式结构解析定义、范围和绑定；开发期可执行配置 SHALL 在执行前被拒绝。

### Requirement: Coverage 与 OpenSpec 保持同步
系统 SHALL 按每个场景及其父 Requirement 的实际文本比较维护基线，明确标记新增、修改、移除和覆盖缺口。结构无效的 Catalog SHALL 拒绝执行；局部行为变化 SHALL NOT 阻止无关范围执行。历史关联与执行事实 SHALL 保留版本身份。

#### Scenario: Scenario 被添加或修改
- **WHEN** 当前场景或父 Requirement 文本与维护基线不同
- **THEN** 相应场景 SHALL 显示有改动与维护入口
- **AND** 不受影响的测试 SHALL 继续可运行，旧证据 SHALL NOT 被视为新行为已验证

#### Scenario: Test Definition 引用了已移除的行为
- **WHEN** 场景被移除或标题地址变化
- **THEN** 工作台 SHALL 展示旧场景与关联的待维护状态
- **AND** 歧义重命名 SHALL NOT 自动改绑或推断历史证据适用

#### Scenario: 当前 Scenario 没有 Test Definition
- **WHEN** 当前场景没有测试或仅有不可执行定义
- **THEN** 目录 SHALL 保留该场景并显示对应缺口
- **AND** 包含该场景的执行范围 SHALL NOT 声称完整通过

### Requirement: Scenario 目录为工作台主入口
工作台 SHALL 围绕 Spec、Requirement、Scenario 的全量目录提供逐层浏览、输入即生效的本地搜索、待维护视图及快捷执行。界面 SHALL 仅用待维护与已完备表达测试准备状态；已完备 SHALL 要求场景基线同步且全部关联定义可执行，SHALL NOT 表示测试通过。维护与执行异常 SHALL 冒泡到父级。

#### Scenario: 浏览与筛选全部行为
- **WHEN** 用户打开目录或输入搜索内容
- **THEN** 目录 SHALL 从当前 OpenSpec 确定性派生并包含没有用例的场景，输入变化 SHALL 在已加载目录中直接筛选，不额外要求提交查询
- **AND** 各层 SHALL 汇总场景数并冒泡待维护标记，场景行 SHALL 用次级文字展示 Spec、Requirement、Scenario 关系；测试组名称 SHALL 收入场景测试明细
- **AND** 刷新 SHALL 是所属视图内的小型操作，页面 SHALL 不保留重复计数、冗余说明或独立状态与标签筛选控件
- **AND** 场景页可见时 SHALL 定期读取并在重新获得焦点时检查变化，自动检查 SHALL NOT 发起 Agent 维护

#### Scenario: 待维护视图剪枝
- **WHEN** 用户进入待维护视图
- **THEN** 界面 SHALL 使用同一层级列表，仅保留待维护场景及其祖先，移除没有待维护子项的分支
- **AND** 搜索和视图切换 SHALL 只改变展示，不改变维护全集

#### Scenario: 浏览层级中的快捷执行
- **WHEN** 用户从 Spec、Requirement 或 Scenario 发起快捷执行
- **THEN** 工具 SHALL 使用该节点关联的真实场景范围与默认执行选项，通过现有 Runner 校验、冻结并产生新 Run
- **AND** 界面 SHALL 展示运行结果或具体不可执行原因，不要求先创建测试集，不把共享用例组伪装成单场景独立执行

### Requirement: 显式维护受影响场景的测试
测试工作台 SHALL 仅在用户发起维护后，以服务端当前全部场景与维护基线的差集为处理全集，维护对应测试定义、关联和必要的可执行材料。用户 SHALL 不再勾选或提交维护子集。接口 SHALL 限于测试工具，不修改冻结的 Sdable 产品连接或生命周期。

#### Scenario: 一键维护完整差集
- **WHEN** 全部待维护场景中存在可自动维护的部分，用户点击维护
- **THEN** 服务 SHALL 冻结当前完整待维护范围，处理其中所有可维护项，并显式保留其余项及原因
- **AND** 界面筛选、折叠、搜索 SHALL NOT 缩小处理范围；只要有可维护项按钮 SHALL 可用
- **AND** 必要的内部批次 SHALL 自动处理并保留父 Requirement 的完整边界，不要求用户分批或因单批上限静默截断
- **AND** 已写入部分 SHALL 保留真实进度；后续失败、取消或冲突 SHALL 保留剩余待维护，SHALL NOT 把部分更新显示为全部已完成
- **AND** 旧的人工 Scenario 子集维护入口 SHALL 明确拒绝，不保留双轨

#### Scenario: 成功维护
- **WHEN** Agent 依据冻结的要求、差异与已有测试返回合法可应用变更
- **THEN** 工具 SHALL 校验范围、来源、结构、引用和基线后应用
- **AND** SHALL 显示维护摘要和已更新待验证，不要求聊天界面或手工 JSON

#### Scenario: Agent 输出不可应用
- **WHEN** 输出格式错误、越出选定范围、存在未解决问题或无法安全生成可执行材料
- **THEN** 工具 SHALL 显示具体问题并保留相应待维护状态
- **AND** SHALL NOT 修改 OpenSpec、降低断言以适配现状或写入通过事实

#### Scenario: 维护期间基础变化
- **WHEN** 维护期间 Catalog 或所选 Scenario 再次变化
- **THEN** 旧结果 SHALL 被拒绝应用并说明冲突，现有内容 SHALL 保持

#### Scenario: 维护取消失败或进程中断
- **WHEN** 调用失败、超时、取消或协调进程退出
- **THEN** 工具 SHALL 保留诊断和未完成状态，提供显式重试
- **AND** 未发布的结果 SHALL NOT 覆盖旧定义或产生成功标记；发布结果不确定时 SHALL 保留可能已被引用的材料并显示未确认，不能声称旧定义必然未变

### Requirement: 仓库定义通过产品动作维护
工作台 SHALL 通过测试集表单与场景维护动作更新唯一仓库 Catalog，保留并发保存与受限源文件发布。旧整份 JSON 编辑 UI、HTTP 写入入口和旧配置读取 SHALL 被移除或明确拒绝。

#### Scenario: 旧编辑入口失效
- **WHEN** 用户访问旧 Catalog JSON 编辑或校验写入入口
- **THEN** 服务 SHALL 明确拒绝，界面 SHALL 不再包含 JSON 编辑控件或隐藏高级入口

#### Scenario: 原子应用维护材料
- **WHEN** 合法维护产生新的可执行测试材料
- **THEN** 工具 SHALL 先发布受限且不可变的新材料，再以一次 CAS 发布 Catalog 引用
- **AND** 发布前失败与冲突 SHALL 不改变旧定义或任意已有源文件；仅在可靠确认未被引用时 SHALL 清理本任务未发布材料
- **AND** 维护 SHALL 对整批拟移除用例核对显式测试集范围；若会移除最后的显式选择，SHALL 提示先修改该测试集并保留原范围
