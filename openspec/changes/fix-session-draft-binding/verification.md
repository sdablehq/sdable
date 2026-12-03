# 验证记录

日期：2026-10-03。代码基线：`28e5d8fa3a3530983712b18de591e3cb89b9fdf2`，在其上验证本次工作区改动。其他并发改动不属于本次提交。

## 原因验证

普通 Chromium 指针拖放、首条提交和失败重试在原实现中能通过。进一步扣留一次真实拖放产生的 click，等待绑定 Draft 渲染后再派发，原实现的 `.chat-workspace--change` 消失，测试失败。该实验确认零延时清空点击抑制会允许同一拖放派生的 click 覆盖 Draft。

修复后同一实验通过。新 pointerdown 重置抑制、超过拖放阈值开启抑制，取消 timer；空白展示直接读取 `ChatSurface.draft`，首条提交显式接收同一个 Draft。

这是生产前端、真实浏览器指针和受控 click 调度的证据；未采集用户原生 App 的实际事件序列，不能声称已原生复现该时序。

## 已执行检查

| 检查 | 实际结果 |
| --- | --- |
| `node --test quality/cases/contracts/chat-governance.test.ts quality/cases/contracts/session-rail-presentation.test.ts quality/cases/contracts/session-feedback.test.ts quality/cases/contracts/test-catalog.test.ts` | 57 通过；含 Current Scenario basis 与 Catalog 绑定检查。移除了冻结旧内联 callback 写法的一条正则断言，其行为由新交互测试覆盖 |
| `PLAYWRIGHT_BROWSERS_PATH="$HOME/Library/Caches/ms-playwright" pnpm exec playwright test --config playwright.config.ts quality/cases/preview/session-draft-binding.spec.ts --workers 1` | 7 通过，35.3 秒；普通拖放、接纳前失败重试、独立鼠标/Enter/Space、延后派生 click、无目标拖放 |
| 同一 Playwright 命令选择 `project-session-rail.spec.ts` 与 `subagent-detail.spec.ts` | 13 通过、1 失败；失败是下述已有 Board fixture 问题 |
| `pnpm typecheck` | 4 个项目、693 个维护源码覆盖通过；Catalog 构建发现的 Principles 调用遗漏已修正 |
| `OPENSPEC_TELEMETRY=0 node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate fix-session-draft-binding --strict --no-interactive` | 严格校验通过 |
| `node quality/run-test-plan.ts frontend-build --no-report` | 通过 1/1；含运行资源、TypeScript、前端生产构建、质量产物隔离与 chunk 检查。run `2026-10-03T08-38-20-070Z-21f56f43` |

## 保留的失败和边界

- `project-session-rail.spec.ts:114` 的 `Board and Rail share the same identity mark, while status stays at card top-left` 在拖拽开始前失败：期望 2 个 `.board-card-shell[data-change-identity="0"]`，实际 0 个。将该 fixture 导入的 `ProjectSessionRail` 替换为基线源码重跑，仍是同一失败；本次其他产品修改不在该 fixture 的导入链内。基线对照结果：`.test-results/session-draft-binding-baseline/results.json`。按任务范围保留问题，没有修改 Board 或放宽断言。
- 初次 Catalog run `2026-10-03T08-26-23-599Z-bf8abe4e` 在冻结输入时发现测试文件变化，未执行构建。第二次 run `2026-10-03T08-31-12-743Z-b914358e` 编译资源后在 TypeScript 阶段失败，原因是本次入口收敛遗漏 `openPendingBehaviorSession` 的一个 Principles 调用；已改为从 `sessionActions` 调用，并重新验证。
- Catalog 构建会冻结当时整个工作区，因此包含当时其他并发任务的输入；本次 7 个源码与测试文件均已核对与冻结输入一致；Git 提交按文件隔离本次变更。运行产物保存在 `.test-results/runs/`，不纳入正式源码。
- 浏览器使用生产 React 组件和前端 IPC wrapper；Host 返回、Session 持久化及 Provider 为显式 fixture。测试验证真实发送请求及结果展示，不宣称已验证 Host 落盘或真实 Agent。
- 没有升级正在运行的原生 SDable，没有改写既有 Session 绑定，没有执行 Human Accept、Current 推广或发布。真实 Agent、原生 App 复验及治理收口仍待完成。
