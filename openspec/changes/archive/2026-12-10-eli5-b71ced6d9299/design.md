## Context

当前 BehaviorWorkspace 按 principleScopeTab 过滤；创建命令和详情范围也引用这个 Tab。Core 已合并可见目录并拥有 key、scope、application、revision。Host 的 application_storage/sources.rs 在新库事务内按 ApplicationStore 写入初值。scope-domain-projections 的重叠点是目录读取归属；unify-application-visual-system 的重叠点是公共内容留白及原 scope tabs 的定位描述。收口时将后者的原则定位对象对齐为卡片区与工具栏，沿用公共留白。simplify-desktop-interface-copy 的空态创建入口继续适用。

## Decisions

1. 在 BehaviorWorkspace 删除 scope tabs、分栏过滤、分范围空态和旧“移至”按钮。渲染当前项目权威目录的有序副本，以 principle.key 绑定卡片、正文点击、拖放和详情。总数取合并目录。创建草稿初始 project + optional，允许创建时显式选范围与纳入方式；详情从 selectedPrinciple.scope 取值。移除 useProjectPrinciples、编辑身份及 ProjectEntry 对旧 Tab 的依赖。
2. 随包收录微软 Fluent Emoji Flat 的 globe_showing_asia-australia_flat.svg，按现有第三方许可清单登记来源与 MIT。独立按钮固定卡片右上，按 Composer 水印的位置与裁边方式（60×60、top -18px、right -10px 作为起点），等比、零旋转。Global 原色，Project 对同一 SVG 用 CSS grayscale(1)。可见区域可点击；按钮有键盘焦点、当前状态与目标的中英文名称/提示。正文按钮与地球按钮为兄弟，裁切仅限图形，避免遮住正文、焦点或点击热区。
3. 卡片左下复用已安装的 antd Segmented 小尺寸，素色轨道、选中块、深浅主题跟随现有 token。base 显示“始终纳入 / Always”，optional 显示“按需选用 / Manual”。同步共用词条的创建、详情和 Change 原则选择。两个分类入口复用 reclassifyPrinciple 与现有按 key/revision 的更新、回执和刷新。读取当前卡片 key 的任务状态；保存期间禁用该卡两项，成功按已保存的分类重排，失败显示实际错误并恢复交互。
4. 工具栏右上“排序 / Sort”沿用 BoardTimeFilter 的 Base UI Popover 右对齐定位，内容为两行单选 Segmented。第一行“作用域优先显示 / Scope first”，选“全局 / Global”或“本项目 / Project”；第二行“同一作用域内优先显示 / Within each scope”，选上述两种纳入方式。选择立即排序，浮层保持打开。默认 Global 优先、Always 优先。同两级的卡片保持目录原顺序。仅在 Principles 页的展示副本排序，不改变 Change 选择或 Agent 上下文顺序。排序为本机跨项目视图偏好，按既有前端 localStorage 模式保存两值。首次使用默认值，存储不可用时本次视图仍可排序。
5. 只在全新应用库首次写入 app.principles 时，由 Core 的 PrincipleStore::create 在空 store 创建 Global + Base 记录，随 App 现有事务提交，复用 key 分配与 revision。标题“ELI5”，正文逐字为“Talk to me ELI5 by default and go deeper if I ask.”。保留普通 PrincipleStore::default() 的空目录语义。种子适用于所有界面语言；已有应用数据、用户改名、移动或删除后重开均按已保存事实读取。此次只改新库的初始业务值，沿用当前存储格式。

6. 在 BehaviorWorkspace 的原则弹窗移除可见的“Principle 标题”“Principle 内容”分区标签及对应英文、分类说明小字。详情标题与铅笔图标同排，按钮紧跟实际标题末端；长标题允许换行。正文编辑图标锚定正文区右上，预留文本空间。字段与图标保留本地化可访问名称。沿用按字段编辑、保存、取消、失败反馈。创建态的标题 input 与正文 textarea 初始值为空，均省略 placeholder 属性，不呈现示例、提示或替代说明。两项通过本地化可访问名称区分。首次使用的示例由目录中的 ELI5 提供。
7. 直接创建入口统一打开一个弹窗。在标题与正文之间放两个独立小号 Segmented，分别为“全局 / 本项目”（Global / Project）和“始终纳入 / 按需选用”（Always / Manual）。替换只读范围及 Base 复选框。每次打开新建默认 project + optional，切换只更新本次草稿，保持另一组选值、标题与正文，保存才将最终两值一起交给创建命令。直接创建的范围由创建草稿唯一持有：打开时显式置 project，用户切换时写入草稿，保存时只读该草稿。删除 principleScopeTab、setPrincipleScopeTab、范围 Tab 事件和创建调用链上的隐式取值、兼容读取与回退。ProjectEntry、useProjectEditors、projectActionScope、useProjectEditIdentity、useProjectPrinciples 与 BehaviorWorkspace 的创建路径同步调整；详情按记录自身 scope 读取。排序偏好、刚查看的卡片、上一次创建选择均不参与本次创建 scope 的推导。讨论入口沿用既有行为。

## Verification

四种卡片分类和四种排序组合可独立对照。端到端从全新应用的 ELI5 起步，创建本项目 Manual 原则，验证排序、切换、失败回读及重开。验收同时记录实际展示和 Agent 获取的有效原则。