# Scenario coverage

本 Proposed delta 由既有 `quality/cases/preview/composer-selectors.spec.ts` 验证。Current 与 Catalog 的现有绑定保留，推广不属于本次施工。

| Requirement / Scenario | Verification |
| --- | --- |
| Composer permission selection targets the next Turn / Change permission during sending | running permission selection：实际 IPC 保留当前输入权限，下一次使用新选择 |
| Composer permission selection targets the next Turn / Open and dismiss the shared permission selector | 权限菜单只展示能力选项，保留指针、键盘、选中态与 Escape |
| Composer projects Provider permission support / Initial selection follows Agent capabilities | Cursor/OpenCode 能力 fixture 下默认选择 requestApproval，实际提交使用同值 |
| Composer projects Provider permission support / Switch to a Provider with fewer permission modes | 切换能力集合时隐藏不支持模式、派生安全选择并验证 IPC；保留仍支持的显式选择 |
| Composer projects Provider permission support / Missing capabilities block submission without invented choices | 空能力时不展示权限菜单，不产生鼠标或 Enter 提交 |
| Composer projects Provider permission support / Permission capability recovery | 能力恢复后自动投影有效选择，提交参数匹配界面 |
| Composer projects Provider permission support / Full access requires an explicit selection | 仅 fullAccess 时不自动选中，Human 明确选择后才提交 |

浏览器运行生产 React 组件和 Session actions，Host/Provider 为显式 fixture。这些检查不建立原生 App、真实 Agent 审批、Human Accept 或发布证据。结果单独记录在 verification.md。
