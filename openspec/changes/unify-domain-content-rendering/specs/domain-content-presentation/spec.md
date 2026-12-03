## ADDED Requirements

### Requirement: 领域内容渲染与入口容器职责分离

系统 SHALL 为执行、Definition 文档和 Evidence 提供按领域内容分类的共享渲染能力，并将历史中相同内容适配到该能力。读取控制器 SHALL 管理来源、身份、版本、订阅与已有命令；内容组件 SHALL 管理类型呈现及局部阅读状态；入口容器 SHALL 管理对象选择、位置、布局、关闭与导航。共享渲染 SHALL NOT 建立新的业务状态、持久模型、运行时或 Agent 参数。

#### Scenario: 同一事实从不同入口阅读

- **WHEN** Human 在两个已支持入口查看身份、版本和阅读方式相同的领域内容
- **THEN** 内容类型、正文、必要状态、失败与来源说明 SHALL 一致；容器 MAY 使用适合入口的尺寸和布局
- **AND** 摘要与完整阅读的差异 SHALL 明示，不得因入口不同改变事实含义

#### Scenario: 阅读与业务操作分离

- **WHEN** Human 展开步骤、切换文档、查看原件或打开历史
- **THEN** 这些阅读交互 SHALL 只改变局部阅读状态
- **AND** 确认、接纳、业务重试、恢复和 Accept SHALL 继续通过原所属控制器及准入执行，不由内容渲染触发

#### Scenario: 同一内容刷新保留阅读选择

- **WHEN** 同一对象收到更新，或语言、主题和容器尺寸变化
- **THEN** 仍有效的步骤选择、文档页签和展开状态 SHALL 保留
- **AND** 对象切换 SHALL 不继承另一对象的异步结果；实际已不存在的选择 SHALL 回到该内容规定的有效位置

### Requirement: 执行对象跨入口共用真实步骤内容

系统 SHALL 在执行进度、执行记录详情与既有聊天执行卡中复用同一执行内容呈现。含子步骤的父步骤 SHALL 复用 managed-execution 的固定一行活动摘要与主动展开规则，跨入口保留失败、等待和按执行及步骤身份绑定的阅读现场。完整内容 SHALL 依据 ActionExecution.steps 与 dependsOn 以唯一的步骤列表表达状态、耗时、失败与输出，依赖 SHALL 在对应步骤详情中可读；SHALL NOT 同时绘制重复的步骤依赖图。完成步骤 SHALL 通过绿色确认图标及可访问状态表达，SHALL NOT 额外展示“已完成”或“Completed”；折叠摘要 SHALL 保留必要状态与失败。ActionExecution SHALL 保持执行事实来源，关闭视图 SHALL NOT 取消 Host 工作，受理 SHALL NOT 被解释为成功，启动操作完成 SHALL NOT 代替当前 Service 就绪观察。

#### Scenario: 同一次启动在进度与记录中查看

- **WHEN** Human 查看同一 Change 的 approveAndRun、resumeChange、startPreview 或 stopPreview 执行
- **THEN** 进度入口与执行记录详情 SHALL 能按精确执行身份打开共享内容，记录入口 SHALL 使用覆盖启停含义的本地化名称
- **AND** 记录 SHALL 保留原 Action kind 与状态，不复制另一份历史执行对象；既有聊天执行卡的出现资格 SHALL 保持

#### Scenario: 真实依赖分叉与损坏输入

- **WHEN** 执行含并行步骤、汇合、失败依赖，或输入含重复步骤、未知依赖、循环
- **THEN** 步骤详情 SHALL 仅列出已声明依赖，步骤列表 SHALL 区分失败步骤与受其阻塞的后继，不通过列表顺序推断串行依赖
- **AND** 无效依赖 SHALL 显示可定位异常并保留步骤文字，SHALL NOT 绘制重复图形、按数组顺序补造依赖或把派生阻塞写成持久步骤状态

#### Scenario: 旧事件与旧快照晚到

- **WHEN** 同一执行的新 revision 已显示，随后旧事件、旧快照或其他对象的请求结果到达
- **THEN** 各入口 SHALL 按归属、执行身份和 revision 拒绝旧结果覆盖，重新打开时 SHALL 从既有读取路径恢复
- **AND** 合法删除与查询范围变化 SHALL 继续由权威投影决定，不得因合并缓存复活记录

#### Scenario: 失败与终态重新打开

- **WHEN** 启动快速失败、执行完成或失败后 Human 关闭并重新打开详情
- **THEN** 首个回执已经终态时 SHALL 仍显示结果；终态耗时 SHALL 使用可证的领域时间，失败摘要在收起输出时 SHALL 保持可见
- **AND** 查看或关闭 SHALL 不启动重试，未记录的时间 SHALL 保持未知

#### Scenario: 执行输出与运行日志区分

- **WHEN** 同一 Attempt 和 Service 曾多次启停，或执行没有可归属输出
- **THEN** 步骤详情 SHALL 保留所属执行的已记录内容；仅有 Attempt 和 Service 归属的持续日志 SHALL 标为运行日志
- **AND** 无可靠执行归属的日志 SHALL NOT 标成该次执行的历史输出；缺失、轮转、不可读或尚无日志 SHALL 如实说明

### Requirement: Definition 文档共用目录与正文呈现

系统 SHALL 在聊天审阅、Change 详情、修订比较与历史材料中复用 Definition 文档的类型目录、Specs 集合、正文、本地化结构关键字和空态。流式或中断材料 SHALL 保留其真实完整性；展示转换 SHALL NOT 改写权威 Markdown。各入口 SHALL 保留既有阅读布局、当前或历史依据与精确确认语义。

#### Scenario: 完整文档跨入口一致

- **WHEN** 相同 Definition 文档被用于聊天审阅、详情、修订比较或历史阅读
- **THEN** 各入口 SHALL 使用相同文档类型、Specs 身份和正文转换；中文结构关键字按 Current 规则投影，未知关键字保留原文
- **AND** 审阅的六个固定页签、详情的 OpenSpec 文档导航与比较布局 SHALL 保留各自职责，不重复维护正文解释

#### Scenario: 流式乱序与中断材料

- **WHEN** 文档乱序到达、Human 已选择某页签，随后 Turn 中断
- **THEN** 已到达材料 SHALL 保持可读，仍有效的阅读选择 SHALL 保留，中断状态 SHALL 明示
- **AND** 总览 SHALL 不补空文档或骨架；中断与部分材料 SHALL 不被标记完整或允许确认

#### Scenario: 没有文档与完整的空 Specs

- **WHEN** 尚未形成文档，或完整 Definition 的 specs 集合为空
- **THEN** 两种事实 SHALL 保持区分，并消费对应入口已有的中性空态或无需求提示
- **AND** SHALL NOT 从 Requirement 数量、空字段或缺失指纹反推已经存在的文档内容

#### Scenario: 修订阅读不跨越确认边界

- **WHEN** Human 比较现有与拟议 Definition，或查看旧确认材料
- **THEN** 显示 SHALL 保留各自修订与材料来源；确认操作 SHALL 继续绑定原精确 proposal 和 revision
- **AND** 历史或已中断材料 SHALL 不获得当前确认操作，提交失败 SHALL 保留原控制器的输入与重试能力

### Requirement: 历史正文按已记录领域内容分发

系统 SHALL 在已有有界 Change 历程接口内按受支持事件类型分发正文，并复用相应领域内容组件。分页、分组、关联、historyVersion 与适用性 SHALL 保持历史模块所有权；历史内容 SHALL 来自事件正文或已核验不可变引用。读取历史 SHALL NOT 用当前对象补全缺失历史，也不得将诊断摘要升级为完整快照。

#### Scenario: 历史材料在当前对象变化后阅读

- **WHEN** 当前 Definition 或 Evidence 已变化，Human 打开其旧事件
- **THEN** 领域内容 SHALL 展示该事件保存的原文及历史依据，适用性使用 Host 返回的值
- **AND** 共享内容组件 SHALL 不自行读取最新对象替换旧内容

#### Scenario: 历史阻塞与已记录决定

- **WHEN** Human 查看 humanAttentionRaised 或 humanDecisionRecorded
- **THEN** 正文 SHALL 复用结构化 Blocker 内容，分别展示当时说明、待 Human 操作和已有 resolution
- **AND** 历史 SHALL 只读，不呈现当前可提交的决策表单，不把旧失败标为当前 attention

#### Scenario: Action 历史只有摘要或单步变化

- **WHEN** Human 打开只含步骤键的 actionStarted、单步 actionStepRecorded 或摘要型 actionSettled
- **THEN** 界面 SHALL 只展示事件真实保存的步骤变化、状态或结算摘要，并明确内容范围
- **AND** SHALL NOT 补造完整 DAG、全部步骤、原始错误正文或执行总耗时；另行打开执行对象详情时 SHALL 明示已经切换读取来源

#### Scenario: 事件版本或历史材料不可读

- **WHEN** 事件版本不受支持、正文结构与类型不匹配或材料校验失败
- **THEN** 界面 SHALL 保留可定位错误和已有重新读取路径
- **AND** SHALL NOT 静默渲染为受支持内容、空历史或当前内容；其余受支持事件的既有可读信息 SHALL 保留

### Requirement: 共享内容消费既有视觉与可访问性边界

共享内容 SHALL 使用现有全局视觉角色、错误呈现、焦点规则与可访问阅读控件；主题、字体和容器几何 SHALL 由其已有责任边界决定。共享正文 SHALL 不将聊天卡、Composer 面板与 Modal 互相转换，也不得隐藏失败或既有操作。

#### Scenario: 窄窗口与不同视觉偏好阅读

- **WHEN** Human 在中英文、浅深主题、窄窗口、字号边界或减少动态效果下查看共享内容
- **THEN** 文字、状态、阅读控件与错误 SHALL 可访问，长正文与图 SHALL 有界滚动且键盘可操作
- **AND** 执行更新 SHALL 不因布局变化丢失阅读选择、错误或原有确认边界

### Requirement: 替换的重复内容实现完整退出

每个已迁移内容族 SHALL 收敛到一个语义实现，并迁移所有已登记消费者。旧正文分支、重复类型映射、等价样式和不可达入口 SHALL 随该内容族替换删除。各领域控制器、不同事实来源与尚未纳入范围的内容 SHALL 保留明确边界，不设置旧实现回退或新旧双轨。

#### Scenario: 一个内容族完成迁移

- **WHEN** 执行、Definition 或 Evidence 内容族完成施工
- **THEN** 已登记的实时、完整、摘要及相应历史消费者 SHALL 使用共同内容或明确的部分事实适配
- **AND** 验收 SHALL 包含原调用方、新入口、失败恢复及旧正文和等价映射零残留检查

#### Scenario: 真实 Agent 产物贯穿阅读入口

- **WHEN** 已连接真实 Provider 通过原受治理路径产生适用的 Definition、Action 或 Evidence
- **THEN** 相关真实产物 SHALL 能在其合法入口与可用历史中保持身份、内容和失败信息一致，Agent SHALL 无需填写新的渲染或同步参数
- **AND** 未执行的真实路径 SHALL 明示缺口；组件夹具、文档校验和工程 commit SHALL 不被视为原生验收或 Human Accept
