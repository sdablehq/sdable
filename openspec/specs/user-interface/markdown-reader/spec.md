# user-interface/markdown-reader Specification

## Purpose

为聊天和文档提供共享 Markdown 阅读行为，处理表格、图形及外链，并在渲染或打开失败时保留原内容与恢复入口。

## Requirements

### Requirement: Markdown 外链保留应用界面

系统 SHALL 保留链接说明，网页链接显示真实域名和外链标识。HTTP 和 HTTPS 链接仅在 Human 激活后通过 Host 打开默认浏览器，浏览器预览打开独立页面。来源信息限于链接提供的事实。明确指向本地文件的 Markdown 链接 SHALL 显示文件标签和原位置，桌面端由 Human 主动激活后交给系统默认应用打开。当前 WebView 保持原阅读位置。

#### Scenario: 点击参考链接
- **WHEN** Human 点击合法网页外链，包括键盘、修饰键或中键触发
- **THEN** 系统 SHALL 阻止当前页面导航并打开外部目的地。

#### Scenario: 打开失败后重试
- **WHEN** Host 打开网页或本地文档失败
- **THEN** 系统 SHALL 在当前界面展示本次失败原因，保留原引用并允许 Human 重试；文件引用支持复制完整路径。

#### Scenario: 非网页地址
- **WHEN** 目标是未识别为文件的相对地址或不支持的协议
- **THEN** 系统 SHALL 保持地址可读，并保持当前页面与 Host 空闲。

#### Scenario: 阅读带说明的本地文件引用
- **WHEN** 聊天正文或共享文档含有明确指向本地文件的 Markdown 链接
- **THEN** 系统 SHALL 原位保留作者说明，显示文件图标、文件名及已有行列号，提供完整目标供查阅。说明已完整表达文件位置时只显示一次。辅助技术可读目标，桌面可打开项有可见焦点和“用默认应用打开”的操作名称。
- **AND** 系统 SHALL 在实时消息、完成消息和重开的历史中采用相同规则。单纯显示引用不访问文件；正文和代码中的路径字样按原文显示。

#### Scenario: 打开绝对路径文档
- **WHEN** Human 点击文件标签或用键盘激活它，目标为本机绝对路径上的普通文档，包括系统临时目录中的 HTML
- **THEN** 桌面 Host SHALL 按该文件的系统关联提交一次打开请求。标签中的行列号可查阅，传给系统的目标仅含路径。成功后原会话和阅读位置可继续使用。

#### Scenario: 按来源打开相对路径文档
- **WHEN** Human 激活相对文件引用
- **THEN** Host SHALL 以该消息所属执行工作区，或该磁盘文档的父目录为基准定位文件。项目根目录与独立 worktree 存在同名文件时，打开来源指向的那一份。
- **AND** 来源基准缺失时 SHALL 显示原目标并提供复制；切换项目或重开历史均不得改用当前窗口目录推测目标。

#### Scenario: 提示本地文件打开失败
- **WHEN** 文件已删除、访问被拒、目标为目录或可运行项，或系统无法交给默认应用
- **THEN** Host SHALL 返回与该目标关联的结构化原因。界面保留路径和重试入口；文件恢复后再次激活可成功打开。

#### Scenario: 浏览器阅读本地文件引用
- **WHEN** 阅读环境没有桌面 Host
- **THEN** 系统 SHALL 显示文件说明和可复制的目标，保留原页面。

### Requirement: 共享 Markdown 中的 Mermaid 图形可读且保留源码

系统 SHALL 在普通聊天、方案审阅、Change 文档和其他已有共享 Markdown 阅读入口中，将标记为 `mermaid` 的代码块按相同规则显示为图形。支持范围 SHALL 覆盖流程图、时序图、类图、状态图、实体关系图、甘特图和饼图。成功绘图时 SHALL 默认显示图形，并提供查看与复制该代码块 Mermaid 源码的操作。展示和复制 SHALL 保留源码内容，SHALL NOT 用生成后的图形内容改写原 Markdown。

普通代码块、行内代码和明确选择的原始内容、代码或终端阅读方式 SHALL 保持原有文本语义。阅读图形、展开源码和复制 SHALL 只改变阅读状态或剪贴板，SHALL NOT 提交业务内容、确认 Definition 或改变证明结论。

#### Scenario: 聊天与文档读取同一图形

- **WHEN** 同一份受支持且语法有效的 Mermaid 代码块出现在聊天消息、方案审阅和 Change 文档中
- **THEN** 各入口 SHALL 显示对应图形，节点、标签及关系 SHALL 与源码一致
- **AND** 同一页面的多个图形 SHALL 各自保持完整，不串用其他代码块的内容

#### Scenario: 查看与复制图形源码

- **WHEN** Human 查看图形源码、返回图形或复制源码
- **THEN** 系统 SHALL 提供该代码块的 Mermaid 文本，复制结果 SHALL 是源码而非图形标记或错误提示
- **AND** 原文档和消息 SHALL 保持不变，复制失败 SHALL 保留可读提示和再次复制的操作

#### Scenario: 非图形内容与原始阅读保持原义

- **WHEN** 内容是其他语言的代码块、行内代码，或 Human 选择原始内容、代码及终端阅读方式
- **THEN** 系统 SHALL 保留原有文字、缩进和换行，不将其中的 Mermaid 示例自动转为图形
- **AND** 相邻标题、表格、列表、任务项和普通链接 SHALL 继续遵循既有 Markdown 规则

### Requirement: Mermaid 阅读区分生成中与可恢复失败

系统 SHALL 根据正在阅读的内容本身是否仍在生成，区分等待、成功图形与失败提示。正在生成的文本片段 SHALL 显示稳定的生成中提示并保留查看已到达源码的能力，SHALL NOT 将尚未写完的语法逐次展示为错误。内容不再生成后 SHALL 使用实际已到达的源码尝试绘图。

语法无效、不受支持或绘图失败 SHALL 只影响对应图形区域。系统 SHALL 保留源码、可读原因及已有诊断；可以重新绘图的失败 SHALL 提供显式重试。来源内容更新后 SHALL 按新内容重新处理，SHALL NOT 沿用旧失败。异步结果 SHALL 只应用于仍在阅读的对应内容与主题，旧结果 SHALL NOT 覆盖新内容。

#### Scenario: 连续流式生成后显示图形

- **WHEN** Agent 连续输出一个 Mermaid 代码块，期间内容尚未完成，随后对应文本片段完成
- **THEN** 生成期间 SHALL 保持生成中提示，不反复闪现语法错误或半成品图形
- **AND** 完成后语法有效的内容 SHALL 显示图形，周围消息继续正常阅读

#### Scenario: 生成停止或中断后结束等待

- **WHEN** Mermaid 所属内容停止生成或中断
- **THEN** 图形区域 SHALL 停止生成中提示，并按已到达源码显示可生成的图形或明确的不完整、失败说明
- **AND** 所属消息或文档原有的中断标识 SHALL 保留；图形可读 SHALL NOT 将部分材料变成完整或可确认材料

#### Scenario: 失败保留源码并可恢复

- **WHEN** Mermaid 源码无效、图形类型不受支持或绘图发生错误，随后来源内容被修正或 Human 对可重试错误执行重新绘图
- **THEN** 失败期间 SHALL 显示源码和局部原因，相邻正文及其他图形 SHALL 保持可用
- **AND** 成功恢复后 SHALL 显示当前源码对应的图形；再次失败 SHALL 保留本次原因，不无限自动重试

#### Scenario: 切换内容或主题时旧绘图晚到

- **WHEN** Human 切换消息或文档，来源代码块更新，或主题变化，而旧绘图尚未返回
- **THEN** 旧成功或旧失败 SHALL NOT 覆盖当前内容和主题
- **AND** 重新打开材料 SHALL 从该材料当前可用的源码绘图，不使用另一对象的图形或错误

### Requirement: Mermaid 图形适配现有阅读环境

图形的文字、节点、连线、背景及阅读控件 SHALL 跟随当前应用主题并保持可辨识。系统 SHALL 保持图形比例；超出可用空间的图形 SHALL 能在图形区域内完整滚动阅读，SHALL NOT 撑宽整个聊天或文档页面，也不得仅靠过度缩小文字隐藏溢出。查看源码、复制和适用重试操作 SHALL 支持键盘并具有明确名称与可见焦点。

#### Scenario: 切换明暗主题继续阅读

- **WHEN** Human 在浅色和深色主题间切换，或更新当前主题颜色
- **THEN** 已显示图形及其控件 SHALL 使用当前主题，节点标签和连线 SHALL 仍可辨识
- **AND** 同一内容的有效源码展开选择 SHALL 保留，相邻 Markdown 的样式 SHALL 不受图形影响

#### Scenario: 窄窗口与大图完整阅读

- **WHEN** Human 在应用支持的窄窗口阅读宽图、长标签或多节点图形
- **THEN** 图形 SHALL 保持比例且可以在局部区域完整阅读，页面正文与操作 SHALL 不被遮挡或横向撑开
- **AND** Human SHALL 能通过键盘到达阅读控件并操作必要的局部滚动

### Requirement: Mermaid 绘图保持本地与被动展示

系统 SHALL 使用随应用交付的绘图能力处理 Mermaid，SHALL NOT 将源码发送到外部绘图服务或依赖远程 CDN 才能显示图形。已经可读取的受支持源码 SHALL 能在无外网环境下绘图。图形内容 SHALL NOT 执行嵌入脚本、调用应用回调或直接导航当前应用页面；源码阅读 SHALL 作为文本处理。普通 Markdown 外链仍 SHALL 遵循现有「Markdown 外链保留应用界面」Requirement。

#### Scenario: 无外网环境阅读图形

- **WHEN** 外网不可用，而聊天或文档中的 Mermaid 源码已经可读取
- **THEN** 系统 SHALL 仍能显示受支持图形
- **AND** 绘图过程 SHALL 不请求外部绘图服务或远程脚本

#### Scenario: 图形内的可执行或导航内容保持被动

- **WHEN** Mermaid 内容包含点击回调、脚本形式文本或节点导航声明
- **THEN** 应用 SHALL 不执行脚本或应用回调，也不由图形导航当前页面
- **AND** 相关源码 SHALL 仍可作为文本读取；普通 Markdown 链接 SHALL 保持原有受控打开行为

### Requirement: 共享 Markdown 表格在可用空间内保持可读

系统 SHALL 在普通聊天、Definition 审阅、Change 详情、Evidence 及其他共享 Markdown 阅读入口中，以同一规则呈现 GFM 表格。表格 SHALL 按内容确定列宽；短表头 SHALL NOT 因容器变窄而压缩为逐字换行；单元格内长正文 SHALL 在限定宽度内换行。表格宽度超过可用空间时，系统 SHALL 仅在表格自身的滚动区域内横向滚动，SHALL NOT 撑宽消息气泡、文档正文或整个页面。滚动区域 SHALL 可聚焦并支持键盘横向滚动；不溢出时 SHALL NOT 仅为表格增加额外键盘停靠点。滚动条显示 SHALL 遵循 user-interface/reading-controls 的「宿主滚动区域隐藏滚动条并保持内容可达」Requirement。该呈现 SHALL NOT 改写来源 Markdown、改变表格结构，或赋予表格业务、确认或生命周期含义。

#### Scenario: 窄窗口阅读宽表

- **WHEN** Human 在窄窗口、侧栏或窄消息气泡中阅读列较多或列内容较长的 Markdown 表格
- **THEN** 表格 SHALL 保持单行短表头和可读列宽，并只在表格自身区域内横向溢出
- **AND** 外层消息、文档正文和页面宽度 SHALL 保持不变；键盘 SHALL 能聚焦该区域并阅读被遮挡列

#### Scenario: 长正文与不可断字符串

- **WHEN** 表格单元格包含长段文字、路径或长 URL
- **THEN** 内容 SHALL 在所在列的限定宽度内换行，SHALL NOT 仅因不换行而无限撑宽表格
- **AND** 表格结构、表头与单元格对应关系及来源 Markdown SHALL 保持不变

#### Scenario: 跨入口一致呈现

- **WHEN** 同一表格 Markdown 出现在普通聊天、Definition 审阅、Change 详情和 Evidence 阅读中
- **THEN** 各入口 SHALL 使用相同的表格可读性与溢出规则
- **AND** 各入口既有边框、内边距和表面样式 SHALL 保持；相邻 Mermaid、代码块、列表、图片和链接 SHALL 保持既有呈现

#### Scenario: 键盘与不溢出的表格

- **WHEN** Human 使用键盘阅读溢出的表格，或阅读没有溢出的表格
- **THEN** 溢出时滚动区域 SHALL 具有可读名称、可见焦点，并可用方向键到达被遮挡列
- **AND** 不溢出时 SHALL NOT 仅为表格增加焦点停靠点；隐藏滚动条规则和既有焦点语义 SHALL 保持
