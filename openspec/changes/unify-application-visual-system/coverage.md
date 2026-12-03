# Scenario coverage

2026-10-09 导航部分已推广：“主展示区按页面与讨论目标互斥打开”完整 Requirement 已随生命周期与 Guide Change 纳入 [Current](../../specs/workspace-navigation-presentation/spec.md)，保留本 Change 的 Appearance 语义，并按新 Current 隐藏 Guide 入口。该部分 delta 已移除，避免后续归档恢复旧导航；其余主题能力及验收任务继续保持本 Change 的 Proposed 状态。

| Requirement / Scenario | 验证 |
| --- | --- |
| 宿主界面由全局视觉基础值拥有重复样式 / Human 在宿主界面之间切换 | 样式合约遍历全宿主样式；浏览器检查 Project Library、Board、Detail、Chat、Execution、Settings、Dialog、Preview 宿主容器的明暗主题、字号与颜色。 |
| 宿主界面由全局视觉基础值拥有重复样式 / 开发者新增宿主样式 | 样式合约拒绝未声明的裸圆角、绝对字号、全局颜色重定义；允许有责任的几何例外。 |
| 组件类型各自统一几何与密度 / Human 浏览控件、卡片与弹窗 | 真实 SCSS 编译及组件尺寸浏览器验证，覆盖 14px 默认 UI、字号上下限、中文和英文、窄窗口与原有导航连接形状。 |
| 扁平化层级通过语义表面与有限投影表达 / Human 使用不同交互状态 | 按钮上下文与真实渲染检查 normal、hover、pressed、focus、selected、disabled，浅色/深色和减少动态效果。 |
| 扁平化层级通过语义表面与有限投影表达 / Human 打开覆盖层 | 对话框、菜单和工具提示的层级与关闭恢复检查。 |
| 操作按对象作用域与容器建立一致的视觉焦点 / Human 查看只读或进度弹窗 | `preview-lifecycle.spec.ts` 检查进行中及结束后的单一关闭入口、诊断弹窗关闭；`change-deletion-progress.spec.ts` 检查删除完成态只留标题区关闭。 |
| 操作按对象作用域与容器建立一致的视觉焦点 / Human 在确认弹窗作出决定 | `workspace-settings.spec.ts` 检查 Service 删除与 Bundle 卸载仅保留底部取消和结果动作，取消后没有删除调用；原有项目与 Change 确认流程继续由各自测试覆盖。 |
| 操作按对象作用域与容器建立一致的视觉焦点 / Human 编辑表单或查看对象 | `change-workspace.spec.ts` 检查新建 Change 表单仅有底部取消入口；`workspace-settings.spec.ts` 检查启动测试分支选择和完成态的单一决策区；Board/Detail 同 scope 动作继续由 `align-board-detail-change-actions` 的 coverage 负责。 |

验证须同时运行 OpenSpec strict、Scenario coverage、样式合约、受影响展示测试与构建；浏览器或 fixture 结果不等同已安装 Tauri 原生验收。

## 2026-09-23 工程验证

- 新 Change 及 7 个受影响 active Change 的 OpenSpec strict 校验通过；Current Scenario coverage 命令通过。
- `pnpm build`、`node scripts/check-style-contract.mjs`、`node scripts/check-source-size.mjs` 通过。样式合约现遍历 `src` 的 SCSS/CSS，阻止裸十六进制颜色、绝对字号及裸圆角回流。
- `tests/button-context-sizing.mjs` 的 576 组双主题/状态组合通过。`appearance.spec.ts` 的 11 项浏览器测试通过，涵盖默认 14px、独立代码字号、明暗模式、减少动效、600px 窄窗口及 UI 10/24px 边界。Chat、Execution 和 Settings 的另外 44 项浏览器场景通过。
- 全量 contract 的 435 项中 433 项通过；余下 Agent 输入快照与原生命令错误目录 2 项失败，相关生产源码和测试均未由本 Change 修改。扩大到旧 Change 浏览器集合时，状态 fixture 未出现、Board fixture 未建立卡片且点击被主内容遮挡；这组未作为全界面验收依据。
- 以上为源码、构建和浏览器 fixture 验证；未在已安装 Tauri 应用中完成全界面人工视觉验收，也未推断 Human Accept。

## 2026-09-24 操作焦点验证

本轮两个受影响 Change 的 OpenSpec strict、Scenario coverage、样式合约、源码行数、TypeScript 检查及生产构建通过。受影响的 Preview、Change 创建、Guide、删除和 Settings 浏览器场景共 52 项通过；独立启动测试弹窗回归通过。浏览器场景使用真实组件与 fixture，不等同已安装 Tauri 桌面验收。

## 2026-09-25 语义表面统一

| Scenario | 验证 |
| --- | --- |
| Human 阅读主表面与独立内容单元 | Detail 与 execution-workspace 的真实组件渲染；检查卡片浅投影及 Content/Evidence、日志内部平面；Board、Settings、Chat 对照同一共享角色。 |
| Human 查看附属上下文与临时浮层 | change-description-openspec 检查灰色状态条与主卡叠接，dialog-portal/Settings 检查浮层与关闭恢复。 |
| Human 切换主题和阅读密度 | appearance 与共享表面渲染覆盖明暗、字号边界、自定义主题、键盘焦点、窄窗口和长内容。 |

本轮结果：

- 三个受影响 Change（本 Change、`unify-change-workspace`、`refine-change-workspace-confirmation`）的 OpenSpec strict 通过；Current Scenario coverage catalog、样式合约、源码行数检查通过。
- `tsc -p tsconfig.app.json --noEmit --incremental false --pretty false` 和 `vite build` 通过；使用独立前端检查，不宣称完整原生构建通过。
- Detail、Board、Settings、Project Library 的定向 Node 合约 42/42 通过。旧 stage-card/chat-special/popover/panel/drawer 阴影定义与消费者已全部删除，样式合约禁止重新引入。
- `change-description-openspec`、`execution-workspace`、`appearance`、`dialog-portal`、`settings-cascade`、`project-session-rail` 的扩围浏览器组 74 项中 71 项通过。新增的生产构建 Board/Draft 深色悬停用例通过；更新后的 Detail 灰色状态条、Requirement 独立折叠、生产 CSS 多条 Requirement 层叠检查均通过。
- 生产 CSS 检查发现并删除旧 Requirement 末条边框和 hover 背景覆盖。多条 Requirement 的四边一致，浅投影与主卡共用；Content/Evidence 无内部投影。截图覆盖浅色、深色、640px 窄窗；Appearance 既有用例覆盖自定义主题、字号边界和输入焦点，Dialog/Settings 用例覆盖键盘关闭及状态恢复。
- 扩围失败边界：Appearance 两项仍查找已被并发聊天展示改动替换的旧 activity DOM；本轮未修改这些组件或断言。Settings 单行 Agent 标签栏在 1000px 视口下 clientWidth=782、scrollWidth=827；以 HEAD 相关样式替换后尺寸完全一致，本轮未修改或放宽该断言。
- 独立 `change-detail-status` fixture 为 4/7：两项旧 starting 状态输入与当前投影不符，一项点击被 fixture 的 main 层拦截。使用旧版 Status SCSS 的隔离基线同样为相同 3 项失败；完整生产页面的灰色状态条几何与导航验证通过。
- 本轮只证明源码、生产前端构建和浏览器 fixture 边界；未替换运行中的已安装 Tauri 应用，未执行真实 Agent 或 Human Accept。独立审查提出的三处样式残留已修复并复核。

## 2026-09-26 明暗主题 coverage

本节保留方案要求与检查入口；本轮已执行结果及准确证明边界见 [verification.md](verification.md)。上面的 2026-09-23 至 25 记录只对应旧实现。旧深色阴影断言已按新方案更新；Current coverage catalog 不包含尚未推广的这些 delta，不能代替下表。

| Requirement / Scenario | 验证入口与断言 | 状态 |
| --- | --- | --- |
| 全局基础值 / Human 在宿主界面之间切换 | 生产 CSS 与各页面 fixture；同角色一致，Preview 内容隔离 | 本轮定向自动检查；完整矩阵保留 |
| 全局基础值 / 开发者新增宿主样式 | check-style-contract + 默认目录一致性；无组件私有颜色、dark 装饰阴影零残留 | 本轮定向自动检查；完整矩阵保留 |
| 组件类型 / Human 浏览控件、卡片与弹窗 | 10/14/24px、中文 / 英文、640px、长内容；布局和入口不裁切 | 本轮定向自动检查；完整矩阵保留 |
| 扁平化层级 / Human 使用不同交互状态 | button-context-sizing、appearance、Board / Detail；normal / hover / pressed / selected / focus / disabled / pending / restored | 本轮定向自动检查 |
| 扁平化层级 / Human 打开覆盖层 | dialog-portal / Settings / Tooltip；light overlay、dark 无阴影；Escape / 关闭恢复焦点与草稿，非 Modal 无新遮罩 | 本轮定向自动检查；完整矩阵保留 |
| 扁平化层级 / Human 阅读主表面与独立内容单元 | change-description-openspec / execution-workspace；主卡和 Requirement 同角色，内嵌材料平面 | 本轮定向自动检查 |
| 扁平化层级 / Human 查看附属上下文与临时浮层 | 主卡 / 快捷状态几何、gray 底色差、菜单底色、dark 连接处无装饰 inset | 本轮定向自动检查 |
| 扁平化层级 / Human 切换主题和阅读密度 | appearance / Chat / Settings；system 与手动切换后草稿、附件、折叠、选中、滚动和活动保留 | 本轮定向自动检查；完整矩阵保留 |
| 扁平化层级 / Human 在深色中区分相邻表面 | 三组默认及自定义实际合成底色 ≥1.15:1；保存成对截图并视觉观察；同角色嵌套不误测 | 本轮合约 / 浏览器 / 原生定向检查 |
| 扁平化层级 / Human 在浅色中阅读平面与卡片 | light 对照；浅卡片 / 浮层投影和既有几何，列表和正文保持平面 | 本轮合约 / 浏览器 / 原生定向检查 |
| 可读主题角色 / Human 阅读次要信息和错误 | 实际 backgrounds 上信息文字 ≥4.5:1，含用户消息、代码、placeholder、工具摘要、彩色状态、选择文字 | 本轮合约 / 浏览器 / 原生定向检查 |
| 可读主题角色 / Human 使用输入光标和键盘焦点 | 实际 caret / focus ≥3:1；文本型 input / textarea / select / contenteditable 聚焦前后无强调边框；checkbox、radio、range、color、按钮与链接 2px / offset 2px 且不裁切 | 本轮合约 / 浏览器 / 原生定向检查 |
| 可读主题角色 / Human 识别品牌、身份与业务状态 | 品牌、身份、错误、警告、成功各自映射；必要图形 ≥3:1；不只依赖颜色 | 本轮合约 / 浏览器 / 原生定向检查 |
| 操作焦点 / Human 查看只读或进度弹窗 | 保留单一关闭、不可关闭限制；双主题回归 | 原操作断言回归；完整双主题矩阵保留 |
| 操作焦点 / Human 在确认弹窗作出决定 | 取消及明确结果动作不变；取消无业务写入；双主题回归 | 原操作断言回归；完整双主题矩阵保留 |
| 操作焦点 / Human 编辑表单或查看对象 | 局部 / 页面动作范围不变，窄窗键盘可达 | 原操作断言回归；完整双主题矩阵保留 |

### 配色与页面矩阵

每个页面族至少运行 light / dark 默认值和一组有效自定义颜色；Appearance 另测 contrast 0/50/100、极亮 / 极暗 accent、无效前后景、单主题恢复、全部恢复与 system 双向切换。半透明测试使用实际背景，不能只读未合成的 CSS 值。

| 页面族 | 正常与交互 | 失败与恢复 |
| --- | --- | --- |
| Project Library / Board / Rail | 列表、独立卡、身份色、选中与键盘操作 | 不可用项目、禁用原因、空状态、恢复 |
| Detail / Execution | 快捷状态、主卡、Requirement、日志、Content / Evidence | 当前 blocker 与历史失败区分，重试后表面一致 |
| Chat | 普通 / 预设 / 问答消息、代码、工具、Composer | 等待 Human、回答后继续、错误 / 中断恢复、长输出 |
| Settings / Overlay / Preview 宿主 | 控件、下拉、Tooltip、Modal、侧栏与宿主容器 | 非法输入 / 导入、存储 / 剪贴板失败、关闭恢复、Preview 隔离 |

### 证明边界与执行顺序

1. OpenSpec strict 校验五个受影响 Change；逐个检查 active Scenario 与本节映射，检查相关 delta 无强制 dark 浅投影的冲突。
2. Current Scenario coverage catalog 只验证 Current 基线未漂移；不将 proposed 行冒充已执行 Test Definition。
3. 相称实现测试：appearance.test、样式合约、按钮尺寸与状态、生产构建后明暗浏览器场景。
4. 安装 Tauri 观察与真实 Agent 对话单列证据；不以浏览器 fixture 或 mockup 替代。
5. 同一方案在默认 / 自定义、正常 / 失败 / 恢复中均通过，才进入工程收束；Human 相关决定仍需其明确行为。

### 2026-09-26 方案阶段材料检查（历史快照）

- 五个受影响 Change 的 OpenSpec strict 通过；Current Scenario coverage catalog 通过，未推广任何 Current。
- application-visual-system 的 16 个 Scenario 与 application-appearance 的 15 个 Scenario 均有 coverage 映射；Current 导航 Requirement 的 4 个完整 Scenario 另有映射，设计 / coverage 内部链接存在。
- 候选主文字与辅助文字对 8 类背景的双主题计算共 32 组均 ≥4.5:1；dark 三组必要表面均 ≥1.15:1。这些仅是候选不透明色对计算，尚非产品实际渲染或自定义主题验收。
- 本地设计样例经浏览器检查：明暗切换与输入保留、card / overlay 阴影策略、菜单关闭及焦点返回、输入 caret、材料展开、320/640/1024px 下的 24px 字号无横向溢出；未出现脚本错误。已观察明暗与大字号截图。
- 这组方案检查发生在产品源码实施前。此后已有主题实现、生产组件与隔离原生开发实例检查，实际结果及边界见 [verification.md](verification.md)；样例仍不连接 Provider 或持久化，不可替代工程与人工矩阵。

### Current 导航、active Discussion 与领域内容的主题协调

| Requirement / Scenario | 新旧边界及验证 |
| --- | --- |
| 主展示区按页面与讨论目标互斥打开 / Human 在总体与 Subject Chat Space 之间切换 | 本 Change 的 agent-conversation delta 保留原文；既有会话隔离测试回归 |
| 主展示区按页面与讨论目标互斥打开 / Human 切换主导航场景 | 保留 SessionSpace 动画与身份隔离；主题不触发导航 |
| 主展示区按页面与讨论目标互斥打开 / 主导航连接同一个抬升工作区 | 将 Current 的默认白底扩展为 light / dark / 自定义对应主题主表面；保留无外框、圆角、点阵连续与当前 Nav hover 不变 |
| 主展示区按页面与讨论目标互斥打开 / Settings 保留 Chat Rail | 原内容与 Rail 关系不变，双主题观察 |
| 选中会话仅在 Discussion 为当前目标时与主区域连接 / Human 选择 Rail Session | 同步 unify-discussion-session-selection；连接项与 Main 同底色、无永久 border、选择身份不变 |
| 选中会话仅在 Discussion 为当前目标时与主区域连接 / Discussion 不是当前目标时断开 Session 连接 | light 双向共享阴影、dark 无装饰阴影；切换目标仍按原 store 断开，后台状态不变 |
| 领域内容渲染与入口容器职责分离 / 同一内容刷新保留阅读选择 | 已合入的共享领域正文由原所属 Change 负责选择与数据；本主题切换仅改变视觉投影。跨语言、主题、尺寸、revision 的仓库验证见 [domain-content coverage](../unify-domain-content-rendering/coverage.md)，真实 Provider 与安装版边界仍按该 Change 记录 |
| Host input focus remains flat / Human focuses an app input | application-input-focus delta 规定文本型 input、textarea、select、contenteditable 与 wrapper 平面聚焦，checkbox、radio、range、color、按钮与链接保留中性键盘焦点；本 Change 只补双主题 caret / 轮廓可读性，规则来源见 [application-visual-system Current](../../specs/application-visual-system/spec.md#requirement-host-input-focus-remains-flat) |
| Every error surface exposes diagnostic copying / Copy collapsed and constrained errors | [Current error-reporting](../../specs/error-reporting/spec.md) 已规定共享诊断复制。EvidenceContent 图片失败与 HistoryEventContent 无效结构错误复用紧凑 ErrorProjection，保留原中英文消息和重试，纯文本不补造错误码；error-projection.test.ts 检查共享呈现约束，evidence-original.spec.ts、change-history.spec.ts 检查失败与重试，domain-content-appearance.spec.ts 检查双语言、双主题下的图片错误可见。浏览器用例未单独证明这两处的剪贴板失败恢复；不新增本主题的错误身份或领域验收结论 |

Current 以 init 最新推广结果为基线；上述主题部分仍在 proposed delta，待剩余原生 / 人工验证及明确生命周期决定后另行推广。领域正文和输入焦点各由其 active Change 拥有；本 Change 不从视觉结果推断其业务验收。

## 2026-09-28 主导航页面内容间距

| Requirement / Scenario | 验证 |
| --- | --- |
| 宿主界面由全局视觉基础值拥有重复样式 / Human 切换 Board、Specs 与 Principles | 生产 SCSS 与页面组件的浏览器检查：测量三个页面正文相对左侧导航的起点，以及 Principles scope tabs、卡片列表和 Specs 列表的实际左边界；默认均为 20px。 |
| 宿主界面由全局视觉基础值拥有重复样式 / Human 调整窗口或侧栏宽度 | 检查窄窗与宽窗、不同导航及会话栏宽度；Principle 卡片继续换行，Specs 展开与 Board 列浏览保持可用。 |

本轮执行结果：

- OpenSpec strict 通过；Current Scenario coverage catalog 通过（1492 个 Scenario、49 个 Test Definition），本次新增 delta 的两个 Scenario 均映射到上表，未推广 Current。
- 全宿主样式合约、源码行数检查、TypeScript 无输出检查通过；Principle header/card 与 Spec list 展示合约 4/4 通过。
- 使用既有 `startBuiltAppServer` 生产前端构建与 `evidence-long` IPC fixture，补充 8 张当前项目 Principle 卡片和可展开的 Spec/Requirement/Scenario；实际页面导航及生产 CSS 参与测量。
- 复放旧列表样式时，1600px 窗口的 Board / Specs / Principles 内容起点分别为 20 / 62 / 92px；删除局部居中与最大宽度后，700 / 1000 / 1440 / 1600px × light / dark × 三个页面共 24 次测量均为 20px。窄窗导航折叠后以主内容区边界为基准。
- 1800px 窗口、220px 导航与 300px 会话栏下，三个页面仍为 20px；Principle scope tabs 与卡片列表起点一致，桌面卡片保持 240px，700px 窄窗按原规则整行换行且列表无水平溢出。Spec 的 Requirement 与 Scenario 展开正常；无浏览器脚本错误。已查看 Principles 截图。

以上为隔离的生产前端构建及浏览器 fixture 验证，未操作已安装 Tauri、真实 Provider 或 Human Accept。
