## Scenario coverage

| Requirement / Scenario | 证据 |
| --- | --- |
| Human 可调整 Running 区域高度 / 调整 Running 区域高度 | `quality/cases/preview/project-session-rail.spec.ts` 的「Running 底边可拖动和键盘调高，取消与折叠可恢复」：静止手柄、悬停反馈、移出手柄后仍可拖动、取消回到原高度、键盘调整及上下限、分隔条值和键盘焦点、折叠后恢复。 |
| Running Change 固定区域提供独立滚动与折叠 / 固定区域与滚动列表各自可达 | 同一测试文件的独立滚动用例验证两个区域各自滚动；调整用例验证最小高度仍可见一行、最大高度保留下方空间。 |
| Changes Rail 依 WorkRound 事实归集活动的 Running Change / 存在 Running Change、没有 Running Change；Running Change 固定区域提供独立滚动与折叠 / 区域标题折叠与既有交互 | 同一测试文件的既有用例验证固定区域、空状态、WorkRound 投影、选择和拖放语义。 |

分隔条角色与方向键参照 [W3C Window Splitter Pattern](https://www.w3.org/WAI/ARIA/apg/patterns/windowsplitter/)。沿用 Running 标题作为可访问名称，标题按钮保留折叠操作。

## 实际验证

- 仓库 OpenSpec CLI 严格校验 `resize-running-session-rail`：通过。Current 未推广。
- Session Rail Playwright 回归：17/17 通过；检查了明暗两套窄 Rail 截图。
- Scenario Catalog 与 Session Rail 契约 Vitest：18/18 通过。
- 源文件尺寸检查：通过。
- 全仓类型检查报两处范围外错误：`startupChecks.ts:24` 的并行改动含未显式返回分支；`nativeTurnTime.vitest.test.ts:29` 的存量测试给 `providerDurationMs` 传入显式 `undefined`。未修改这两处。
- 浏览器使用受控 IPC；未运行原生桌面或真实 Agent。调高行为只由前端消费。
