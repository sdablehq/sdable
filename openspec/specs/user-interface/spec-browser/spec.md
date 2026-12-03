# user-interface/spec-browser Specification

## Purpose

Human 在当前项目的 Specs 页按完整能力路径选择文件，阅读原有的 Requirement 和 Scenario，并从选中的文档发起修改提议。规范内容和顺序由 Catalog 提供。

## Requirements

### Requirement: Specs 目录按完整能力路径导航

Specs 页 SHALL 从当前项目 Catalog 返回的完整 capability 路径生成任意深度的导航，同一路径前缀只有一个节点。每一级子目录 SHALL 以一致的缩进和细竖线显示归属。目录和文件标题不显示箭头；有子项时使用加减控件表示收起或展开，支持键盘操作并向辅助技术报告状态。节点能否读文件、能否展开子项分别取决于该节点的文档和子项。具体文件沿用既有 Requirement 与 Scenario 的展开样式、源顺序及键盘交互；“提议修改” SHALL 绑定该文件原有完整文档 key。项目 schema 和 Context 命名不参与目录构建。

页面 SHALL 在取得目录条目后显示导航。打开页面及展开目录均不得触发正文投影或后台预取。打开文件标题时 SHALL 仅请求该文件的语义详情；同次阅读中继续展开 Requirement 或 Scenario 使用已取得的结果。

#### Scenario: 项目仅有平铺文件

- **WHEN** 项目提供 billing 和 release 两份 Spec
- **THEN** 页面 SHALL 直接列出两份可读文件，无需额外展开目录

#### Scenario: 能力路径包含多级纯目录

- **WHEN** 项目只有 payments/refunds/approval
- **THEN** Human SHALL 逐层展开 payments 和 refunds，然后选择 approval 阅读；纯目录没有文件操作

#### Scenario: 目录自身有文件并存在同名叶子

- **WHEN** 项目具有 payments、payments/refunds/approval 与 orders/refunds/approval
- **THEN** payments 的标题 SHALL 打开自身的 Spec，独立控件展开子项；两处 approval SHALL 分别打开对应文件并将完整文档身份交给提议修改入口

#### Scenario: 普通 OpenSpec 项目按需阅读

- **WHEN** Human 打开未安装 sdable-schema 的项目并展开目录
- **THEN** 页面 SHALL 显示目录且不请求正文；展开目录使用已有条目
- **AND** 选中文件后 SHALL 仅加载该文件，保留官方正文顺序

#### Scenario: 文件读取失败后重试

- **WHEN** 目录已显示且所选文件读取失败
- **THEN** 页面 SHALL 在该文件处显示诊断，其他条目仍可浏览；重试仅请求原项目的该文件
- **AND** 切换项目后，先前请求的结果或错误 SHALL NOT 显示在新项目的同名文件中

### Requirement: Specs 以稳定可展开层级展示

系统 SHALL 将 Current Specs 作为默认折叠的单列层级展示，使 Human 能够依次展开 Spec、Requirement 和 Scenario。

界面 SHALL 将约定性标题后缀作为展示冗余隐藏。

文件标题 SHALL 直接打开或收起正文。文件内的 Requirement 和 Scenario SHALL 保留既有的展开样式、递进对齐与键盘操作。

#### Scenario: Human 首次打开 Specs

- **WHEN** Current 包含多个内容高度不同的 Spec
- **THEN** 界面 SHALL 以单列折叠项展示 Spec 标题与 key
- **AND** SHALL 隐藏标题末尾的 `Specification`、重复的 `SPEC` 标签和卡片 Requirement 数量

#### Scenario: Human 逐层查看行为

- **WHEN** Human 依次展开一个 Spec、Requirement 和 Scenario
- **THEN** 界面 SHALL 展示对应的 Requirement 正文、Scenario 标题和 Scenario 正文
- **AND** 每一级 SHALL 提供可识别的展开状态与键盘操作

#### Scenario: Specs 展开层级保留既有展示与递进对齐

- **WHEN** Human 查看 Spec、Requirement 和 Scenario 的可展开行
- **THEN** 三级可展开行 SHALL 保留既有的高度、内边距、文字层级、Spec 标题与 key 排布及 Scenario 内容容器表面
- **AND** 三级可展开行 SHALL 使用无附加 border 的透明 disclosure 表面，而 SHALL NOT 使用 New Session 功能按钮表面
- **AND** Requirement 行 SHALL NOT 展示 `01`、`02` 等两位序号
- **AND** Spec 标题 SHALL 不显示箭头；Requirement 和 Scenario arrow SHALL 分别为 12px 和 10px
- **AND** 两级 arrow SHALL 位于各自标题与辅助信息之后，并持续可见；Requirement 标题 SHALL 保留其所在层级的左起点
- **AND** Scenario 标题与展开后的 WHEN 等正文 SHALL 共同距 Scenario 外框左侧 10px

#### Scenario: Scenario 容器沿用 Requirement 正文底色

- **WHEN** Human 展开一个包含 Scenario 的 Requirement
- **THEN** Scenario 内容容器 SHALL 使用与 Requirement 正文相同的底色
- **AND** Scenario 内容容器 SHALL 保留其边框

### Requirement: Human 通过受控入口提议修改 Current Spec

界面 SHALL 通过始终可见的受控入口提议修改 Current。

“提议修改” SHALL 使用全局 assist 动作目的。

#### Scenario: Human 提议修改一个 Spec

- **WHEN** Human 查看折叠或展开状态下的任一 Spec
- **THEN** 右上角 SHALL 始终呈现可辨识的“提议修改”按钮
- **AND** “提议修改” SHALL 使用全局 assist 动作目的
- **AND** 该按钮 SHALL 无边框、无 box-shadow、无 hover/pressed 位移，并使用与 Principle Base/Optional 未选中态一致的灰色背景，默认浅色主题文字为 `#1f2328`
- **AND** 该操作 SHALL 进入既有受控 OpenSpec Change 路径而不直接改写 Current
