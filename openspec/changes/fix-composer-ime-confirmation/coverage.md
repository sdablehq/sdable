# Scenario coverage

本表绑定 Proposed delta；Current 内容与全量绑定保持原状，由 `quality/cases/contracts/test-catalog.test.ts` 校验。

| Requirement / Scenario | 可执行验证 |
| --- | --- |
| Composer 支持 Markdown 结构编辑 / 列表续项与层级编辑 | `composer-submission.spec.ts`：Markdown continuation and native undo；Markdown indentation, empty item exit, and ordinary keyboard navigation；`markdown-rendering.test.ts` 列表语义测试 |
| Composer 支持 Markdown 结构编辑 / 空列表项退出列表 | `composer-submission.spec.ts`：Markdown indentation, empty item exit, and ordinary keyboard navigation |
| Composer 支持 Markdown 结构编辑 / 粘贴 Markdown 结构 | `composer-submission.spec.ts`：Markdown paste stays text and IME does not submit or transform |
| Composer 支持 Markdown 结构编辑 / 原生输入、IME 与 Undo 边界 | `composer-submission.spec.ts`：IME-owned keys（standard composition）及既有原生 Undo 回归 |
| Composer 支持 Markdown 结构编辑 / 输入法确认先结束组合再派发回车 | `composer-submission.spec.ts`：IME-owned keys（WebKit confirmation after compositionend），中文候选词与原样拼音两种草稿 |
| Composer 支持 Markdown 结构编辑 / 组合事件尚未开始的输入法按键 | `composer-submission.spec.ts`：IME-owned keys（processing before compositionstart） |
| Composer 支持 Markdown 结构编辑 / 确认后独立回车仍可发送 | 全部 IME-owned keys 用例最后独立 Enter，只收到一次完整草稿；既有 Shift+Enter、Tab、Shift+Tab 与发送失败恢复回归 |

测试复用真实 `AssistantThread` → `AssistantComposer` → assistant-ui runtime → `onSend`；输入法事件为浏览器合成，Provider 为测试回调。尚未执行原生 SDable、真实拼音输入法与真实 Agent Turn，不能据此推断 Human Accept 或 Current 已推广。

成熟方案依据：标准键盘 composition 信号与输入法 processing 信号联合判断，参见 [MDN keydown IME 示例](https://developer.mozilla.org/en-US/docs/Web/API/Element/keydown_event#keydown_events_with_ime) 与 [WebKit 历史事件顺序记录](https://bugs.webkit.org/show_bug.cgi?id=165004#c4)。该 WebKit 缺陷已在上游主干修复，不代表本机已安装 WebView 已包含修复；本地回归直接验证两类事件序列。assistant-ui 的 `submitMode="none"` 保留，发送与 Markdown 快捷键仍由当前共享入口拥有。

实际命令、修复前失败和修复后结果见 [verification.md](verification.md)。
