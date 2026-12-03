| Scenario | 验证入口 |
| --- | --- |
| 排队事件不改变当前页面布局 | `App.return.browser.vitest.test.tsx` 在实际 App 根组件模拟 Host 排队、更新及结算，核对页面位置与顶部内容。 |
| 占用者业务身份可读 | 既有 `gitWriteWait.vitest.test.ts` 与 `error-projection.vitest.test.ts` 核对占用者、操作、超时／取消和恢复诊断。 |

修复前，浏览器回归在第一条排队事件插入顶部区块时失败。修复后，App 浏览器测试、Git 等待诊断和公共错误投影合计 27 项通过。Current Scenario coverage 投影可生成。本次浏览器测试模拟 Host 事件，未在原生桌面或真实 Agent 中触发 Git 竞争。
