## 1. 规范与复现

- [x] 1.1 核对 Current、active delta、GFM 输出和共享调用链，记录根因及修复边界。
- [x] 1.2 建立 Proposed Scenario coverage，以真实组件浏览器用例确认修复前的重复标记。

## 2. 共享展示修复

- [x] 2.1 为两条既有 Markdown 渲染入口接入同一任务项样式，验证单一只读方框和正文对齐。
- [x] 2.2 验证普通、嵌套、多段与代码列表，以及来源更新、明暗主题和窄屏大字。

## 3. 验证与工程收束

- [x] 3.1 运行 OpenSpec 严格校验、Scenario coverage、相关 Markdown/浏览器回归、TypeScript 与样式检查，记录实际结果和证据边界。
- [x] 3.2 审查仅包含本次改动的 staged diff，并以独立 commit 收束。

工程 commit 不代表 Current 推广、原生或真实 Provider 验证、Ready 或 Human Accept。
