# 明暗主题共用的视觉方案

状态：2026-09-26 方案已在独立 worktree 实现，工程验证及剩余边界见 [本轮验证记录](verification.md)。本 Change 仍为 proposed，不表示 Definition 确认、Current 推广、Ready 或 Human Accept。下文“基线”描述实现前状态。

行为权威为 [application-visual-system delta](specs/application-visual-system/spec.md) 与 [application-appearance delta](../configure-application-appearance/specs/application-appearance/spec.md)。本文件解释选择、候选数值和落地方法，不建立第二套产品行为权威。

## 1. 目标、范围与责任

同一信息在 light、dark 中保持相同身份、布局、操作、字号和阅读顺序；主题决定如何表达表面、文字与交互层次。light 保留白色工作表面、灰色附属区域与有限浅投影；dark 采用中性黑灰、近白正文、浅灰辅助信息和无装饰性阴影。

覆盖 Project Library、Board、Change Detail、Chat、Execution、Settings、菜单、Tooltip、Modal、宿主 Preview 工具栏与容器。被测 Preview 内容及系统原生对话框继续由各自拥有者决定样式；品牌图片、Provider 原始终端颜色和用户图片不通过全局滤镜改色。宿主项目标题的既有品牌图像效果保持其独立职责，只检查周边文字是否可读。

主题的最小责任链仍为：useTheme 选择 mode 与读取偏好 → appearanceVariables 生成根级变量 → 全局 token / 共享 mixin → 语义消费者。页面不保存另一份主题状态，不按页面补颜色，不新增可持久化的表面或阴影选项。

## 2. 已确认事实与设计判断

- 实施前的 visual-system delta 强制主表面和内容单元使用浅投影，无法表达 dark 的零装饰阴影方向。
- 当前 dark 的附属底色为 #242629，主卡为 #25272a；2026-09-25 浏览器截图中相邻区域的层次偏弱。当前原生应用的具体缺陷及根本原因尚未确认，截图不代表原生验收。
- appearanceVariables 在自定义 background / foreground / contrast 时，把 editor、widget、surface-raised 投影为同一颜色；只改默认 CSS 无法保留自定义主题中的角色差异。
- 自定义 accent 当前同时写入 focus；ThemeEditor 又重复维护默认三色。落地时应在 Appearance 所属边界收敛默认值与派生规则，焦点独立于品牌色。
- 既有按钮、卡片、浮层、文本输入聚焦和布局机制可继续使用。源码审计不是修改字体、布局、导航或 Core 生命周期的理由。

Current 的“主展示区按页面与讨论目标互斥打开 / 主导航连接同一个抬升工作区”仍以白色背景描述基线，本 Change 的 [agent-conversation delta](specs/workspace-navigation-presentation/spec.md) 保留完整 Requirement 和全部既有 Scenario，只修改背景的主题表达。active unify-discussion-session-selection 的双侧阴影要求同步按主题区分；Nav / Rail 连接选择及空间身份不变。

## 3. 参考方案与适用范围

| 来源 | 采用的约束 | SDable 的选择与限制 |
| --- | --- | --- |
| Human 提供的 Codex 截图（2026-09-26） | 主阅读区较暗、输入区和选中项较亮，正文与辅助信息有明度层次 | 仅作为可见主界面的设计参考；没有从截图确认所有弹窗、焦点状态或准确色值，不把其内容存入仓库 |
| [Fluent 2 Elevation](https://fluent2.microsoft.design/elevation) | 将表面、描边和阴影组织为有限角色，按主题投影 | Fluent 的深色也有阴影；本方案的 dark 无装饰阴影是 SDable 的明确取舍，不冒称 Fluent 要求 |
| [Atlassian Elevation](https://atlassian.design/foundations/elevation) | 深色浮层通过更亮表面区分，限制无意义嵌套，交互使用表面变化 | 不复制其强制搭配 overlay shadow 的约束，不新增整套 elevation 实体 |
| [Fluent UI 语义 token](https://github.com/microsoft/fluentui/blob/master/apps/public-docsite-v9/src/Concepts/Migration/KeepingDesignConsistent.mdx) | 按前景、背景、描边和状态组织 token，避免每个组件各自拥有主题 | 保留现有 SCSS / Appearance，无新组件库 |
| [WCAG 2.2 文字对比](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)、[非文字对比](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)、[可见焦点](https://www.w3.org/WAI/WCAG22/Understanding/focus-visible.html) | 信息文字、必要控件标记与自定义焦点有可测的对比度 | 数值作为验收依据；不把若干颜色对计算通过写成产品获得完整无障碍认证 |

本轮查阅上述官方来源；没有引入外部组件、字体或运行时依赖。

## 4. 共用规则与两种主题的分工

| 维度 | 共用 | light | dark |
| --- | --- | --- | --- |
| 信息、布局、几何 | 同一内容顺序、表面职责、操作资格和滚动位置 | 不因主题增加卡片 | 不因主题改导航或隐藏信息 |
| 层级表达 | 底色、留白、文字、必要轮廓 | 卡片浅投影、浮层有限投影 | 装饰性外投影、内投影、发光全部取消 |
| 文字 | primary / muted / faint 的语义范围相同 | 深灰正文、可读灰色辅助文字 | 近白正文、浅灰辅助文字 |
| 交互 | hover、pressed、selected、disabled、focus 各有语义 | 中性表面逐步加深 | 中性表面按需要提亮 |
| 品牌与状态 | 品牌、身份、警告、错误、成功各自分工 | 现有青色与状态角色 | 适合暗底的青色与状态角色 |

保留 UI 默认 14px、聊天正文 7/6 比例、代码独立 12px、已有字体与字重选择；间距 2/4/8/12/16/20/24/32px，圆角 4/6/8/10px 和 28/32/36px 控件高度继续沿用。现有几何例外与减少动态效果规则保留。

## 5. 表面职责与组合

| 既有职责 | 主要消费者 | light | dark |
| --- | --- | --- | --- |
| 工作区底图 / 连续阅读背景 | 导航外框、列表、Chat Transcript、工作区剩余区域 | 中性浅灰；连续正文可用白色 | 深灰外框；连续正文用更深底色；无投影 |
| 主工作表面 | Detail 主卡、Composer、主要编辑面 | 白色、极弱轮廓、共享 card 投影 | 独立暗灰工作面、极弱轮廓、无投影 |
| 附属上下文 | Detail 快捷状态、内嵌材料、参数与说明 | 灰底、平面 | 与主卡有明度差的暗灰、平面 |
| 独立内容单元 | Board 卡片、完整 Requirement、当前 blocker、Settings 分组 | 与主工作表面共享 card 规则 | 与主工作表面共享无投影规则 |
| 临时浮层 | 菜单、Tooltip、Modal、浮动宿主控件 | widget 底色、弱轮廓、overlay 投影 | 更亮的 widget 底色、弱轮廓、无投影；真正 Modal 保留遮罩 |

表面不是随 DOM 深度自动递增的阶梯。同角色嵌套使用同角色值，通过间距、标题与必要分隔表达包含关系；完整 Requirement 内的 Content / Evidence、日志和附件不再嵌套浮起容器。常规页面独立容器层级不超过主工作表面和内容单元两层。

Detail 快捷状态继续叠在主卡背后，位置、宽度、圆角和出现条件不变。dark 删除空间连接处的装饰性 inset 阴影，以相邻底色保持空间关系；Main / Nav / Discussion Rail 的既有连接区继续禁止永久分隔 border，不为消除阴影增加边界线；选中内描边属于状态标记，可以保留，但不得产生模糊或偏移投影。

浮层不依赖阴影证明遮挡关系；关闭后原焦点、草稿、选中和滚动恢复。非 Modal 菜单不得为了增加对比度引入阻断遮罩。系统原生窗口的系统投影不属于宿主 CSS 的零阴影检查范围。

## 6. 候选默认配色与 token 对应

以下是本方案建议的默认值，不是 Codex 像素采样或已经交付的产品值。最终值由 delta 的可读性和表面区分场景共同约束；微调不得降低其门槛。

| 角色 / 现有 token | light 候选 | dark 候选 | 用途 |
| --- | --- | --- | --- |
| editor / surface | #ffffff | #181818 | 连续阅读与基础正文背景 |
| workbench / titlebar / panel / canvas | 沿用 #f9fafb / #f7f8fa / #f7f8fa / #f5f6f8 | #202020 | 宿主外框与背景 |
| sidebar | #f0f1f3 | #202020 | 两侧导航与辅助栏 |
| surface-subtle / surface-muted | #fafafa / #f3f4f6 | #202020 | 附属与内嵌材料 |
| surface-raised | #ffffff | #2c2c2c | 主卡、独立卡、Composer |
| widget | #ffffff | #363636 | 菜单、弹窗及 Tooltip |
| surface-strong / hover / selected | #e8eaed / #e9ebee / #e1e5ea | #333333 / #383838 / #414141 | 中性控件与普通行状态 |
| pressed（由现有按钮状态 token 拥有） | #dce1e5 | #4a4a4a | 短暂按下反馈，不新增持久角色 |
| text | #1f2328 | #f0f0f0 | 正文、关键结果、主要图标 |
| text-muted | #59616b | #bdbdbd | 时间、来源、说明、工具摘要等有信息文字 |
| text-faint | #8c959f | #858585 | 纯装饰及真实禁用内容；不得承载普通信息或占位提示 |
| border-subtle / border / border-strong | 沿用 #eceef1 / #dfe2e6 / #c8cdd4 | #333333 / #454545 / #5c5c5c | 分隔与轮廓；必要状态标记另按对比度验收 |
| focus / caret | #1f2328 | #f0f0f0 | 中性焦点与输入光标；不随 accent 自动换色 |
| accent | #0b817a | #55c9c0 | 延续 SDable 品牌色 |

card / overlay 阴影在 light 沿用现有两档，在 dark 都解析为 none。card / overlay 的几何 mixin 继续共用；overlay 消费 widget，card 消费 surface-raised，不再让 surface-raised 永久别名到 widget。无需为五种职责建立新的持久字段。

默认 dark 的必要表面组合采用 SDable 内部门槛：连续阅读→独立卡、附属状态→主卡、主卡→浮层的相邻底色对比度至少 1.15:1；候选值分别约 1.271、1.167、1.156。这只是防止角色塌缩的局部门槛，不是 WCAG 指标，也不能替代视觉观察。侧栏连接、同角色嵌套、装饰分隔不套用这一门槛。

## 7. 文字、状态与交互

| 内容或状态 | 规则 |
| --- | --- |
| 普通正文与辅助信息 | 在实际合成背景上均至少 4.5:1；SDable 对信息文字统一采用此门槛，不利用大字豁免降低要求 |
| placeholder、折叠问答中的问题、工具摘要 | 使用可读的 muted；不能因“次要”降为不可读的 faint |
| 当前 blocker、失败原因、验收缺口 | 正常正文色与明确标题 / 图标，状态色仅补充；不减弱为灰色脚注 |
| warning / danger / success / info | 复用既有语义 token；彩色文字仍满足 4.5:1，必要图标至少 3:1；不足时在同一主题投影调整该派生角色，不添加页面补色 |
| 链接 | 保留可辨识下划线或既有明确链接形态；有键盘焦点 |
| 普通 hover / pressed | 只有可交互对象改变对应表面；无移动、缩放、发光或投影变化；现有 Detail Tab 不响应 pointer hover 的规则保留 |
| selected / expanded | 同时保留选中线、勾、展开方向或语义标记；hover 不覆盖已选中身份；与 Main 连接的 Nav / Session 项使用 Main 同一底色，普通 selected token 不覆盖该连接面 |
| 输入 focus | 默认 dark 为近白 caret、light 为深灰 caret；文本型 input、textarea、select、contenteditable 与包裹区域保持平面，遵循 application-input-focus delta，不新增 focus 外框 |
| 非文本操作控件 focus-visible | 复用 2px 轮廓和 2px offset，默认中性焦点；在相邻底色上至少 3:1，且不被裁切 |
| disabled | 禁用资格来自原业务事实，保留尺寸和文案；不响应 hover / pressed；禁用原因使用正常信息文字门槛 |
| pending / loading | 仅投影真实活动；保留按钮宽度与已有进度语义，减少动态效果时仍可识别 |
| 文本选择 / 代码 / 终端 | 宿主选择背景和前景保持可读；宿主代码随主题，外部 ANSI 或截图不全局反色；失败输出继续可复制、展开和滚动 |

品牌青色只用于已有品牌及动作责任，Change 身份色只用于对应标记和精确关联；不把所有选中行涂青，不把状态色扩展成整屏底色。Provider 标记继续消费既有明暗资源或受控前景色。

## 8. 自定义主题与持久化

继续使用 sdable.appearance.v4 与 sdable.theme。每个 mode 仍只有 accent、background、foreground、contrast；字体、字号、字重、侧栏和动态偏好跨主题共享。无 Schema 版本升级，无自动迁移，无新主题实体。

1. 默认三色由 Appearance 所属的单一默认值目录提供，Settings 色板与投影消费同一目录；CSS 默认 token 与目录之间设置一致性合约，组件不再手写副本。
2. 自定义 foreground / background 为用户输入种子；只从这一份输入生成 editor、附属面、card、widget、普通控件、按钮、中性描边、文字、focus / caret 与必要语义色。dark 向可读前景方向提高表面明度，light 向前景方向形成灰色附属面；不把所有表面直接赋为 background。
3. contrast 的 0/50/100 表示同一角色模型内的柔和 / 标准 / 强区分，0 仍保留文字、焦点和必要表面的下限；100 不产生白色大描边、发光或额外阴影。
4. 投影算法保持确定性：按主题有序生成候选表面，限制在前景 / 背景混色区间，验证每个实际使用的文字和状态色组合；派生 muted、焦点和状态前景在同一函数中寻找满足门槛的最接近值。候选不满足时给出失败，不在消费者静默补色。用户明确输入的 foreground / background / accent 不被静默改写。
5. 颜色输入、颜色选择器、contrast 和 JSON 导入均先校验完整候选主题，再提交该 mode；非法字段或无法满足可读性与表面门槛的组合被原子拒绝，保留上一次有效主题和可修正的输入，显示具体原因。修改未选中的 mode 也执行相同校验。
6. 本机已有 v4 值若不满足新增语义校验：不自动覆盖原值；先应用当前 mode 的安全默认投影并明确提示该主题未应用，保留可查看和复制的原始值，直到 Human 修正或明确恢复此主题。其他有效 mode 和字体偏好保留。主题未修复时不得由“重试保存”静默覆盖原始偏好。
7. 保存失败沿用可见错误与显式重试；当前内存中的有效设置仍可使用，重启不声称未持久化值已保存。解析失败、剪贴板失败沿用现有错误入口。
8. theme 切换、system 配色变化和跨窗口 storage 事件均投影同一偏好，不因主题更新丢失草稿、附件、滚动、折叠、选中或业务活动；reload 恢复已保存的主题，会话与草稿仍按其所属模块的既有规则恢复，不新增持久化责任。恢复单主题只恢复该 mode 的颜色，全部恢复沿用现有语义。
9. 侧栏透明度在 Appearance 内确定性派生：对背景的黑 / 白端点作最坏情况合成校验，在既有透明度上限内选取满足门槛的透明度；不采样桌面、不新增背景观察进程。无可行半透明值时使用同主题实色侧栏并在既有偏好区说明，用户偏好仍保留；配色修正后重新计算。系统减少透明度始终使用实色。浏览器再检查实际合成结果。

这些拒绝和恢复语义现已接入完整候选校验与设置恢复；验证覆盖语义不合法的完整 JSON、旧值保留及存储失败，见本轮验证记录。派生规则与校验应处于 Appearance 最近的共同边界，无身份、无生命周期，不建设通用主题引擎。

## 9. 页面落地映射

| 界面 | 必须覆盖的组合 | 保留的产品行为 |
| --- | --- | --- |
| Project Library | 普通 / 选中行、不可用项目、搜索、空状态、错误和恢复 | 注册、打开、移除资格 |
| Board / Rail | 普通和 Draft 卡、hover / selected / disabled、身份色、空列和长标题 | Change 分组、顺序、操作资格 |
| Detail | 主卡 / 快捷状态、Tabs、Requirement、Content / Evidence、blocker 与历史 | 折叠、证明、编辑、确认与恢复入口 |
| Chat | 正文、用户消息、预设消息、问答、工具 / Reasoning、代码、Composer | 来源身份、活动事实、Human 回答与滚动 |
| Execution | 运行步骤、日志、失败输出、恢复操作、状态图标 | Host 的真实状态与输出顺序 |
| Settings | 分组、输入、选择器、色板、导入失败、恢复和保存失败 | 一份 Appearance 与现有权限 |
| Menu / Tooltip / Modal | dark 零阴影、叠层、遮罩、focus、Escape / 关闭恢复 | 菜单非模态、对话框准入与焦点返回 |
| Preview 宿主 | 顶栏、边界、失败提示与浮层 | 被测页面不继承宿主外观 |

## 10. 最小施工顺序

1. 先修改并评审本次 delta 与 coverage；保持 Current 不动。
2. 在 Appearance 边界收敛默认值、完整角色投影与校验。先证明默认 / 自定义 / 保存失败 / 非法保存恢复闭环，再连接消费者。
3. 修改共用 token、card / overlay mixin、focus / caret 与按钮状态。删除 dark 旧投影及局部阴影入口，不保留兼容开关、别名或隐藏旧路径。
4. 迁移上表消费者；逐个确认静态、hover、pressed、focus、selected、disabled、pending、错误和恢复。
5. 以同一份 fixture、同一 viewport、同一交互顺序双主题对照，并覆盖真实 Agent 输出和已安装 Tauri 应用。
6. 完成检查后只提交所属改动；代码 commit、Spec 校验和 mockup 均不代替生命周期收口或 Human Accept。

## 11. 验收与完成定义

具体映射在 [coverage.md](coverage.md)。默认与自定义均测 light / dark / system；覆盖 UI 10/14/24px、代码独立字号、中英文、640px 窄窗、长内容、减少动态和减少透明度。至少验证成功、拒绝、错误与恢复，而不是只检查截图背景色。

- 静态合约：主题 token 对称；组件无私有主题值；dark 装饰性 box-shadow / filter drop-shadow / text-shadow 零残留；功能性无模糊状态内描边单独审查。
- 色彩合约：真实背景合成后的普通文字 ≥4.5:1，必要控件图形、自定义 caret 与键盘焦点 ≥3:1；dark 三组必要表面 ≥1.15:1。各类数值分别标明标准依据或 SDable 本地规则。
- 浏览器：生产 CSS 的表面差异、阴影、交互状态、焦点与布局断言；主题切换不丢失草稿和状态；非法主题不提交；原始偏好恢复不覆盖。
- 原生观察：在已安装 SDable 中对照 light / dark，检查真实窗口、半透明侧栏、菜单、Modal、文本 caret、键盘导航与多窗口同步。
- 真实 Agent：同一受控对话实际经历文本、工具、等待 Human、回答后继续及失败 / 恢复；只记录主题表现，不通过主题测试执行 Definition 确认或 Accept。
- 历史用例断言必须更新为按主题区分；原来“阴影不为 none”或“两个颜色不相等”不能证明新方案通过。

## 12. 当前交付边界

方案阶段的[设计样例](../../../.visualizations/sdable-light-dark-scheme.html)仍只用于比较层级与交互方向。正式实现与本轮真实产品检查见 [验证记录](verification.md)；样例不代替生产组件、原生或 Provider 证据，Current 推广继续独立处理。
