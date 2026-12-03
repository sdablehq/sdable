# 明暗主题实现与验证记录

日期：2026-09-26。下列首轮记录基于 `ca0b281ae9402d3fb101dd3e1cdb8555afbfc874`，对应主题提交 `78def969b6e817f2da27714acf590a2a8e0fddce`；最新 `init` 整合结果见文末。实现位于独立 `codex/light-dark-themes` 分支。本次主题 delta 未推广 Current；整合时保留 `init` 已完成的其他 Current 推广。

## 实现范围

- `appearance.ts` / `theme-colors.ts` 统一默认色板与完整语义投影；字段仍为 v4 的 accent、background、foreground、contrast。light 保留共享浅投影；dark 的主表面、附属面、card、widget 分别为 `#181818`、`#202020`、`#2c2c2c`、`#363636`，不使用装饰阴影。
- 共享 card / overlay、Nav / Main / Discussion Rail 及宿主信息文字统一迁移。light 双向连接阴影保留；dark 关闭连接阴影。零模糊的功能性状态内描边保留，不改成影响布局的边框。
- 文本 caret 与键盘 focus 使用中性前景，独立于 accent；输入保持静止表面。信息文字、状态、按钮三态、身份色及必要表面门槛统一校验，实际禁用文字允许较弱表达。
- 设置对完整 mode 原子校验。拒绝输入仍可修正；语义失效的已保存 v4 原值可查看、复制和修正，安全默认只作为明确标注的投影。读失败不覆盖未读取值，写失败支持合并无冲突跨窗口更新后重试。
- 半透明只作用于侧栏，按黑白背景端点确定性选择透明度；无安全值则明确说明并暂用实色。系统减少透明度保留原偏好。

## 自动检查

| 检查 | 本轮结果与证明范围 |
| --- | --- |
| 全部 Node contracts | 458/458；含新增配色与存储恢复合约 |
| Appearance 浏览器 | 19/19；默认 / 自定义、0/50/100、非法完整 JSON、旧值保留、读写与剪贴板失败、跨窗口、系统配色、减少透明度、焦点及连续操作竞态 |
| 生产 Board / Detail / OpenSpec | 18/18；默认与有效自定义的 light / dark、card 和连接阴影、hover、Requirement、窄窗、现有操作语义 |
| Chat 展示浏览器 | 12/12；工具、消息、代码、失败 / 中断、问答与折叠；标题 hover 检查实际合成颜色对比度 |
| Execution 浏览器 | 30/30；主卡、blocker、history、Requirement 内嵌平面、日志失败恢复、草稿与选择保留、Preview iframe 隔离 |
| Dialog / Rail | 3/3 与 8/8；Portal、关闭限制、会话隔离及导航选择 |
| Settings cascade | 7/8；剩余一项是基线同样存在的横向滚动断言冲突，见下节 |
| 按钮矩阵 | 576 个 theme / context / purpose / icon / state 组合通过 |
| TypeScript / 样式 / 源文件大小 | app noEmit、style contract、check-source-size 均通过；CSS 默认值与共享投影逐值一致，dark 装饰阴影入口受合约约束 |
| 构建 | Vite 生产构建及隔离 Tauri dev 原生构建通过；未使用有 TS7 baseUrl 既有问题的根 `tsc -b` 代替 app 检查 |
| OpenSpec | 五个受影响 active Change strict 与 Current Scenario coverage catalog 通过；proposed 场景另由各 coverage 表映射 |

浏览器各组去重后为 97 项通过、1 项确认存在于基线的失败；不是全仓浏览器、全部 Provider 或发布包认证。

可复现入口：

```sh
node --test tests/contracts/*.test.ts
node node_modules/typescript/bin/tsc -p tsconfig.app.json --noEmit --incremental false --pretty false
node scripts/check-style-contract.mjs
node scripts/check-source-size.mjs
node tests/button-context-sizing.mjs
node node_modules/vite/bin/vite.js build
node node_modules/@playwright/test/cli.js test tests/preview/appearance.spec.ts tests/preview/change-description-openspec.spec.ts tests/preview/chat-turn-presentation.spec.ts tests/preview/execution-workspace.spec.ts tests/preview/dialog-portal.spec.ts tests/preview/project-session-rail.spec.ts tests/preview/settings-cascade.spec.ts --workers=1
node quality/run-test-plan.mjs coverage
```

`openspec validate <change-id> --strict` 的 change-id 为本 Change、configure-application-appearance、unify-change-workspace、refine-change-workspace-confirmation、unify-discussion-session-selection。

## 基线失败与测试修正

Settings 的 `connection sections preserve disabled providers and bounded controls align` 要求 Agent 标签栏无横向溢出，但既有 CSS 明确使用不换行、固定按钮宽度与 `overflow-x: auto`。独立导出基线后运行同一未改断言，基线与本分支均为 clientWidth 782px、scrollWidth 827px，七个按钮逐一同宽。本次该文件只改颜色、焦点与轮廓，未修改布局，也未删除或放宽失败断言。

旧“深色 box-shadow 不为 none”断言已替换为按主题的明确行为，并保留 hover、内嵌平面和边界检查。Review 草稿用例原先把后台只读轮询计入“不得写入”的总调用数，存在时序误报；现精确断言打开意见不会调用 `save_change_review`，后续失败、重试、持久化断言完整保留。曾与前端构建并行读取 dist 导致一次空页面；构建完成后顺序重跑生产组通过，没有增加等待时长掩盖故障。

## 原生与真实 Agent 边界

原生实例使用独立 bundle identifier、独立 App Data 和临时 Git 项目，通过既有 Preview Tauri runner 构建运行。验证身份后才注册测试项目；没有使用日常 SDable 的数据目录。

已通过真实 WKWebView 观察 light / dark 的 Nav、主表面、Rail、Composer、表单、文字与 caret；light 连接 inset 存在，dark 为 none，Composer 为 light 白色 / dark `#2c2c2c`。窗口置前为 visible 后核对实际计算样式；稳定截图由测试驱动结束有限 CSS transition 后读取，不能把切换中间帧当作稳定样式。light / dark 的新建会话按钮分别实测为 `#f3f9f8` / `#1b2120`，Composer 阴影分别为共享 card / none。局部测试脚本、观察 JSON、原生构建记录及截图保存在 worktree 的 `.test-results/theme-native/`，不是持久化产品 Evidence。

真实 Codex `gpt-6-sol` 在临时项目执行只读缺失文件检查、README 恢复读取、代码展示与 `sdable_request_form` 等待。测试回应是自动化的非授权字段，不能表示 Human Definition 确认或 Accept。两次观察 / 测试驱动延误触发了真实表单超时，旧 tool 记录保持 Incomplete。最终重试通过真实 Host `respond_agent_interaction` 提交测试值；Provider 返回 `Theme flow complete: Native theme sample`，Turn completed、pending interaction 为 null，原生页面显示同一结果，README 内容保持不变。该回复由自动化调用 Host 完成，未把它冒称为原生表单按钮人工提交。

本轮原生证据是独立 Tauri **开发实例**，不冒充已安装发布应用验收。完整安装版页面矩阵、系统原生弹窗、所有 Provider、真实 macOS 辅助偏好及跨原生窗口组合仍需独立观察；浏览器系统偏好仿真和源码合约不能代替这些证明。工程 commit 不表示 Ready、Accept、合并或发布。


## 最新 init 整合与复验

整合日期：2026-09-26。合并基线为 `init` 的 `4d14efa2d6893abec7799c1ec463bc12cde06f93`，主题来源为上述 `78def969`。三个 GPT-6 Sol / high subagent 分别负责 Spec、样式和测试，由主 agent 协调冲突处理、原生验证和工程收束。

### 规范与实现对齐

- 保留 `init` 新增的 Execution、Definition、Evidence、History 共享内容和 Host service schema 表单，主题通过原有语义投影服务新旧消费者。继续删除旧 `ExecutionProgress.scss`，没有恢复已移除的正文入口。
- 沿用 `init` 的部分 Current 推广结构，主题的新行为留在 active delta；覆盖表指向新的共享内容与服务表单用例。文本输入、textarea、select、contenteditable 及其外壳保持静止焦点表面；checkbox、radio、range、color、按钮和链接仍有可见的中性键盘焦点。
- 共享 Execution 文本使用可读 accent，Evidence 图片缩放标记使用 overlay contrast；light 连接阴影保留，dark 装饰阴影为 none。
- 新共享 Evidence 图片加载失败和 History 无效正文使用既有 `ErrorProjection`，保留原错误信息及恢复动作，符合 Current error-reporting 的统一诊断复制要求。未新增第二错误模型；这两处尚未单独观察剪贴板失败恢复。
- 旧服务选择源码合约改为核对 `ProjectEntry → ChangeDefinitionSection → shared fields` 的实际路径，保留选择行为断言。新增浏览器焦点检查使用真实 Tab 导航；鼠标后直接调用 `focus()` 不等于触发 `:focus-visible`，因此只修正测试驱动，没有为测试修改产品焦点行为。
- 相对整合基线，本任务未修改 Current Spec、coverage catalog、依赖清单或 Host/runtime 实现。继承的 `init` 变更不作为主题任务的新能力声明。

### 复验结果

| 检查 | 最新结果与范围 |
| --- | --- |
| 全部 Node contracts | 470/470 通过，含共享错误呈现、主题语义、恢复和最新组件路径 |
| 浏览器回归 | 23 个文件、230 个不同场景，最终 229 项通过；1 项同样存在于最新 init，见下文 |
| 新增/调整的主题浏览器用例 | appearance、input-focus、workspace-settings、domain-content-appearance 四文件复跑 59/59；已包含在上行去重总数中 |
| 按钮矩阵 | 576 个组合通过 |
| TypeScript、样式、源文件大小、文案 | app noEmit、style contract、source-size、copy 检查通过；source-size 保留已有声明式目录登记例外 |
| 构建 | Vite 生产构建和包含最终共享错误修正的隔离 Tauri dev 构建通过 |
| OpenSpec | 7 个相关 active Change strict 通过；Current coverage 为 33 个能力、1474 个场景、46 个测试定义、0 个未绑定场景 |
| 原生与真实 Agent | 独立 Tauri dev 的实际 light/dark 页面、计算样式和截图已核对；真实 Codex 只读 README 回合 completed，pending interaction 为 null |

七个 strict Change 为：unify-application-visual-system、configure-application-appearance、unify-change-workspace、refine-change-workspace-confirmation、unify-discussion-session-selection、render-service-configuration-schemas、unify-domain-content-rendering。

首次广泛浏览器运行是 224 通过、6 失败；其中 5 项为上述键盘焦点测试驱动问题，四文件复跑后全部通过。原始失败记录保留，不将复跑的 59 项重复计入总数。唯一剩余项是 `tests/preview/settings-cascade.spec.ts:76` 的 `connection sections preserve disabled providers and bounded controls align`，在第 93 行的标签栏无溢出断言失败。使用最新 `init` 的 `4d14efa2d` 源码和相同未改断言独立复跑，在同一行失败，证明它不由本次整合引入；未跳过、删除或放宽此断言，也未顺带修改标签栏布局。

本轮本地日志位于 worktree 的 `.test-results/theme-init-merge/`：`contracts-final.log`、`app-tsc-final.log`、`style.log`、`sourceSize.log`、`copy.log`、`buttons.log`、`browser.log`、`browser-results.json`、`appearance-final.log`、`settings-baseline.log`。这些是施工验证输出，不是持久化产品 Evidence。

### 原生观察及证明边界

最终原生实例仍使用独立 bundle identifier、独立 App Data 和临时项目。真实 Codex `gpt-6-sol` / medium 只读 README 后返回 `Integrated theme verified` 及原文件代码块；Turn 为 completed，README 保持不变，没有新建 Change、确认 Definition 或执行 Accept。对应回合 ID 为 `d2d5937b-9369-4799-8b68-31856caed305`。

实际 light 页面：Nav/Rail 为 `#f0f1f3`，主表面和 Composer 为白色，连接 inset 与共享 card 阴影存在，caret 为 `#1f2328`。实际 dark 页面：Nav/Rail 为 `#202020`，主表面为 `#181818`，Composer 为 `#2c2c2c`，上述表面阴影均为 none，caret 为 `#f0f0f0`。截图已逐张检查，正文、代码块和输入区域可读。观察记录为 `native-observations.json`、`native-agent.json`、`native-agent-events.json`，截图为 `native-light.png`、`native-dark.png`，均在本轮日志目录下。

这些证据覆盖最终集成代码的隔离原生开发实例与一个真实 Agent 只读回合，不代表已安装发布应用、全部 Provider 或共享领域内容所有真实执行/证据入口已经验收。相关 active Change 的剩余原生验收与 Current 推广任务保留；工程提交或 Git 合并不代表 Human Accept 或发布。

## 2026-10-09 导航部分 Current 推广

2026-10-09 导航部分已推广：“主展示区按页面与讨论目标互斥打开”完整 Requirement 已随生命周期与 Guide Change 纳入 [Current](../../specs/workspace-navigation-presentation/spec.md)，保留本 Change 的 Appearance 语义，并按新 Current 隐藏 Guide 入口。该部分 delta 已移除，避免后续归档恢复旧导航；其余主题能力及验收任务继续保持本 Change 的 Proposed 状态。

本次只确认这一 Requirement 的组合与差量清理，不重写历史主题验证，也不补记安装版、人工作业或完整主题验收通过。
