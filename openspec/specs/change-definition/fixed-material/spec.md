# change-definition/fixed-material Specification

## Purpose

规定新建与修订时方案正文的编写依据、准备和校验使用的 Git 材料与语言，以及 Change 如何判断文档是否仍适用于当前意图。发生失败时，保留源检出、原版本和诊断，执行按固定输入恢复。

## Requirements

### Requirement: Definition 在单一精确提交上隔离准备

系统 SHALL 持久记录 Definition Agent 实际读取的精确 commit，并将该材料基础沿准备、完整 proposal 和 Human 确认传递给保存 Action。Definition instructions、文档写入、strict validation、Requirement 派生与提交决定 SHALL 使用同一精确 commit；Host SHALL 在该 commit 的受管隔离 worktree 中写入和校验，可按同一材料重建临时目录。源检出的未提交内容 SHALL NOT 成为输入，临时目录或 Agent 存活 SHALL NOT 成为持久方案的唯一载体。

#### Scenario: 在 dirty source 上准备 Definition

- **WHEN** Human 请求正式 Definition，且源检出包含 tracked、untracked 或 conflict 内容
- **THEN** 系统 SHALL 从持久记录的精确 commit 准备临时隔离 worktree
- **AND** instructions 与后续 Host 保存 SHALL 使用相同材料基础
- **AND** 源检出的未提交内容 SHALL NOT 成为 Definition 输入

#### Scenario: Definition 验证并持久化成功

- **WHEN** Human 确认的完整 Definition 在临时 worktree 中完成写入并通过 strict validation
- **THEN** Core SHALL 原子持久化精确 documents、fingerprint、派生 Requirements 与对应 observation commit
- **AND** Host SHALL 仅回收已证明属于该执行的临时 worktree
- **AND** Definition SHALL NOT 依赖临时 worktree 持续存在

#### Scenario: Definition 材料或验证失败

- **WHEN** 精确 commit 无法解析，或临时 worktree 的创建、写入、验证、身份复核失败
- **THEN** 系统 SHALL NOT 记录部分 Definition、fingerprint、Requirements 或新的 observation
- **AND** Draft SHALL 保持可重试并展示可操作诊断
- **AND** 系统 SHALL NOT 通过源检出继续或接纳其中的未提交内容

#### Scenario: 源检出在 Definition 期间变化

- **WHEN** instructions 已基于一个 commit 返回后，源检出或 changeRef 在 Human 确认前发生变化
- **THEN** 保存 SHALL 继续只验证该持久材料基础与确认文档
- **AND** SHALL NOT 静默切换到新的 source HEAD、changeRef HEAD 或未提交内容；实际业务 revision 冲突仍按确认命令检查

#### Scenario: 创建与修订选择各自的明确材料来源

- **WHEN** Host 分别为 Project 新建完整方案与既有 Draft／Running／Ready Change 修订准备 OpenSpec 材料
- **THEN** 前者 SHALL 解析 Project HEAD，后者 SHALL 解析该 Change 的 destinationRef，并各自只绑定本次准备得到的精确 commit
- **AND** 创建、登记、Human 确认和保存的既有边界 SHALL 保持，准备 SHALL 不提前创建 Draft 或采纳修订
- **AND** 方案材料来源 SHALL 由调用场景明确选择，并由 Host 在准备开始时解析和持久绑定一次：Project 新建完整方案使用 Project 的 HEAD；既有 Draft、Running、Ready 的统一修订使用当前 Change 的 destinationRef。已经持久接纳的保存或修订继续使用其原绑定材料。Host SHALL 从该材料提供 OpenSpec instructions 与所需 Current Spec 上下文，并在相同材料上完成 strict validation、Requirement 和 Spec impact 派生。Agent SHALL 只提交方案内容，SHALL NOT 被要求重复填写 commit 或维护可由 Host 确定的材料与业务基础。目标引用缺失或不能解析时 SHALL 明确拒绝，不回退到 HEAD、执行工作区或未提交文件。引用随后推进 SHALL NOT 单独使已绑定的材料失效。结构及 delta 校验 SHALL NOT 被表述为业务语义正确、实现完成或 Human 确认。

#### Scenario: Agent 上下文与校验使用同一固定材料

- **WHEN** Agent 在准备后读取所需 Current Spec、生成并提交完整方案，且来源分支随后推进
- **THEN** Host SHALL 向 Agent 提供原准备材料的 instructions 与相关 Current Spec，并使用同一材料完成 strict 校验和派生
- **AND** Agent SHALL 不需要传回材料 commit；Host SHALL 不从活动工作区重读 Current Spec 或将新分支头偷偷替换为本次基础

#### Scenario: 明确来源不可用时拒绝而不替换

- **WHEN** 当前场景要求的来源引用缺失，或准备与校验所需的已绑定材料无法解析或读取
- **THEN** Host SHALL 返回具体材料错误并保留原业务事实，不登记新的可确认结果
- **AND** SHALL NOT 猜测另一个分支、借用执行工作区或通过补默认材料继续

#### Scenario: 精确材料的 Git 读取执行失败

- **WHEN** 方案准备、校验或保存读取精确材料时，Git 查询因命令启动、资源占用、执行、结果读取或必需结果解析失败而未取得所需事实
- **THEN** 系统 SHALL 返回该读取失败的原始分类、身份及可用原因，保留既有方案和已提交事实，不登记新的可确认结果
- **AND** SHALL NOT 将失败当作没有 HEAD、合法空仓库、无分支或材料身份不一致，也不要求 Agent 为消除环境故障而改写方案正文
- **AND** 本 Requirement 涉及的 Git 读取 SHALL 区分成功取得事实、经成功查询证明的合法无值，以及查询执行或结果读取失败。命令无法启动、资源使用锁被占用、执行失败、输出读取失败或必需结果不可解析时，系统 SHALL 保留所属边界的真实错误及可用诊断，SHALL NOT 将该失败转换为没有 HEAD、空仓库、无分支或工作树提交不一致。只有成功取得所需事实后，系统 SHALL 判断提交是否匹配及本次材料是否满足干净要求。合法 unborn、detached HEAD 和未完成 Git 操作 SHALL 继续由既有具体操作准入规则解释，读取成功 SHALL 不扩大执行或删除权限。

#### Scenario: 成功读取合法空仓库或 detached 状态

- **WHEN** Git 查询成功并明确给出尚无提交的分支或 detached HEAD 的实际事实
- **THEN** 系统 SHALL 区分真实无提交与真实无当前分支，按各操作既有规则处理，不把合法无值当作命令故障
- **AND** 该观察 SHALL 不改变原有精确提交、托管归属、Git 操作、写入和材料封存的准入条件

#### Scenario: 成功读取后确认材料确实不同

- **WHEN** 读取成功取得实际 HEAD 和所需工作区事实，且本次要求的提交不匹配或隔离校验材料确实包含不允许的修改
- **THEN** 系统 SHALL 继续拒绝该材料并提供本次实际观察到的差异依据；源检出与已持久方案 SHALL 保持不变
- **AND** SHALL NOT 通过重置或覆盖来伪造匹配，也不借用源检出、忽略真实差异或替换已绑定提交；所属临时材料仍 SHALL 按原归属与释放证明收束

#### Scenario: Draft 没有执行工作区也能准备与校验
- **WHEN** Human 请求修订一个尚未 Approve & Run、没有冻结 Definition 或执行工作区的 Draft
- **THEN** Host SHALL 在该 Change 的精确目标提交上完成隔离准备及适用的文档校验，并把真实 Draft 基础交给统一修订流程
- **AND** 系统 SHALL 不创建 Attempt、伪造冻结 Definition 或借用源检出的未提交内容；缺失目标引用或真实材料故障 SHALL 按原规则拒绝

#### Scenario: 设置选择和隔离材料分别绑定

- **WHEN** Settings 已保存新默认 schema，方案准备所用提交仍记录旧默认值
- **THEN** Host SHALL 使用已保存选择的精确 schema 身份，在固定提交提供的材料上准备指令、校验和派生。包内资产按绑定读取；项目外部 schema 的定义与模板从固定提交取得并核对摘要。缺失或失配时报告具体材料。

### Requirement: Change 区分意图与当前适用的方案

Change SHALL 保存自身的 Description 和可选的已确认 OpenSpec。由 Spec 派生的 Requirements 可以为空。方案只消费 Catalog 给出的规范语义。服务选择、截图、执行许可及最终接纳均有各自的决定入口。

#### Scenario: 缺少文档或可选验证手段

- **WHEN** Change 只有 Description，或有效方案没有 Spec 差量、服务或截图
- **THEN** 系统 SHALL 保留无文档或零 Requirement 的实际状态，向方案 Agent 提供可选服务的身份、名称、类型、Preview 能力及当次选择的有界摘要，允许提示 Preview 或截图的用途；校验失败不赋予方案资格，不补造文档、证据或启动批准。

#### Scenario: 已交付材料的适用基础变化

- **WHEN** 直接编辑了 Draft 的语义输入、目标或关联上下文
- **THEN** Change SHALL 使旧确认及派生的 Draft Requirements 对当前输入失效，保留原文可读；仅引用推进、标题变化或原值保存保持已有适用基础。新的确认可建立新的适用基础，冻结历史仍保留。换基准分支经确认后保留 Description 和原方案文档，清空失效的 Draft 派生 Requirements。

#### Scenario: 为既有意图提交文档

- **WHEN** 普通方案生成的 Description 与现有 Change 意图不一致
- **THEN** 系统 SHALL 拒绝写入。专用修订提案可明确提出新 Description，经过 Human 精确确认后才可改变原意图。

#### Scenario: 按项目语言初始化一套文档

- **WHEN** 使用项目设置的中文或英文初始化 OpenSpec
- **THEN** Host SHALL 对中文传递 `--language Chinese`，对英文省略可选语言参数，保存一套权威文档。显示标签不会改写 Markdown。

#### Scenario: 实时写入拒绝旧意图字段

- **WHEN** 调用方创建 Change 或提交完整方案时只提供 `story` 或 `contract` 而没有 `description`，或调用方在结构化完整方案请求中混入任一旧字段
- **THEN** 系统 SHALL 明确拒绝该输入，保留原材料，不创建 Change 或登记新版本。调用方可移除旧字段，按当前入口以 `description` 提交意图；系统不读取别名、补空意图或改写文档正文中的同名词语。

### Requirement: 首次生成的方案要求可直接审阅

Agent SHALL 在方案 Spec 正文中直接写清要求的标题、作出承诺的主体、单项义务及可观察的 Scenario，使 Human 能从同一份原文判断承诺与边界。

#### Scenario: 首次生成可读要求

- **WHEN** Agent 首次为 Definition 编写包含 Requirement 的 Spec 正文
- **THEN** 交付的 Spec 原文 SHALL 直接说明谁在何种条件下产生何种可观察结果，以及该承诺的适用边界；判断该要求无需再生成另一版说明。

### Requirement: 新建和修订的编写指引按可独立验收的承诺组织规格

编写完整规格时，系统 SHALL 引导 Agent 先核对本次可用的 Current 与方案材料。每条 Requirement 表达一个可独立验收的可观察承诺；承诺本身改变时修改其所属 Requirement，保留仍适用的 Scenario。

#### Scenario: 新建方案包含同一主题下可分别验收的结果

- **WHEN** Agent 使用 Project 方案创建或编辑工具编写完整文档，同一主题下的两个结果可以分别交付并验收
- **THEN** 指引 SHALL 要求为每个结果查找已有归属，复用对应的 Requirement，无归属的结果单独建立 Requirement。

#### Scenario: 修订时为同一承诺增加边界场景

- **WHEN** Agent 准备修订已有 Change 的规格，仅需说明同一承诺在另一条件、异常或恢复时的表现
- **THEN** 指引 SHALL 要求在原 Requirement 内增加或修改对应 Scenario，保留其他仍适用的场景。

#### Scenario: Sdable 起草指引展示新域和首份能力

- **WHEN** Agent 读取已绑定 Sdable 工作流的方案编写指引
- **THEN** 指引 SHALL 给出同次提交 contexts 与 specs 的最小示例，说明只改已有域的行为时提交对应 Spec delta 即可。示例仅随 Sdable 起草指引提供。
