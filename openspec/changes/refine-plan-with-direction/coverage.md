# Scenario coverage

| Scenario | 验证入口 |
| --- | --- |
| 空方案与已有方案 / 方案与输入的对应提醒 / 点击自动开始完善 | `quality/cases/preview/change-description-openspec.spec.ts` 验证无方案、已有方案、换分支后方案失效的按钮与弹窗标题及纯文本按钮，并覆盖取消、首条请求正文与品牌气泡，以及空白默认请求。 |
| 多材料共享限制与旧证据 | 沿用 Current 的 Catalog 覆盖，Scenario 原样保留。 |
| 运行中的其他讨论不禁用完善入口 | 同一浏览器套件覆盖不同 Agent 组合下目标 Change 的路由和权限。 |
| 准入失败后恢复 / 完善请求按目标去重且互不串扰 / 真实拒绝与未知结果保持原恢复边界 | `useProjectEntrySessionActions.vitest.test.ts` 与 `session-feedback.vitest.test.ts` 覆盖完整正文恢复、原样重试复用 Turn 和预设元数据、编辑后保留动作标题并重算分段、重复确认、未知结果核对和迟到结果隔离。 |

浏览器及 IPC 合约测试使用受控 Host 响应。原生 App 和真实 Agent 需单独验证。

## 方向弹窗初版验证

- OpenSpec strict 校验通过，Proposed 六条 Scenario 均有覆盖映射。
- Playwright 定向六项通过，验证确认前无发送、取消后恢复焦点、多行方向进入首条消息、空白使用默认请求，以及无关讨论运行中的路由与权限隔离。夹具使用当前 Board、会话导航和 Turn 通知。
- 定向 Vitest 三份、50 项通过，覆盖明确拒绝后完整输入恢复、重复提交、未知结果和目标隔离。
- 以已提交的锁文件和本次补丁在隔离目录运行 `node quality/typecheck.ts`，12 个项目、1467 个维护源码通过。同一工作区的并发依赖改动导致工具权限回调夹具出现类型错误，相关文件不属于本次改动。


## Draft 入口标题验证

- OpenSpec strict 校验通过，八条 Proposed Scenario 均有覆盖映射，Current Scenario coverage 矩阵生成成功。
- Playwright 定向八项通过。覆盖首次生成、已有方案、切换目标分支后保留旧方案、按钮与弹窗同名、纯文本按钮，以及现有讨论入口的取消、默认请求和准入行为。
- 桌面前端 TypeScript、源码行数检查及 diff 空白检查通过。

## Running 入口与会话标题

「Running 使用已有方案语义」由 `ChangeDefinitionCurrent.browser.vitest.test.tsx` 的实际入口、`useProjectEntrySessionActions.vitest.test.ts` 的提交与拒绝恢复，以及 Host `refine_session_title_uses_the_admitted_human_direction` 的持久 Session 读回验证。标题保留 Core 的单行与长度规则；旧 Session 标题不重写。
