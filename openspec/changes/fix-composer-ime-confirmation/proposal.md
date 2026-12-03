# 修复 Composer 输入法确认误发送

## Why

共享 Composer 的自定义键盘入口只检查 `KeyboardEvent.isComposing`。部分 macOS WebKit 的输入法确认事件先结束 composition，再发出 `isComposing=false`、`keyCode=229` 的回车，现有代码因此进入发送；同一判定也遗漏 Markdown 快捷键。既有浏览器用例仅合成 `isComposing=true`，未覆盖该顺序。

## What Changes

- 在共享 Composer 键盘入口同时识别标准 composing 标志与 IME processing 按键，先让输入法处理，再判断发送和列表编辑。
- 明确候选词确认及原样固定拼音不发送、不清空草稿、不改写列表；确认后的独立 Enter 继续正常发送。
- 扩展真实 React Composer/runtime 浏览器用例，覆盖不同事件顺序、输入法拥有的按键及后续发送、换行和失败恢复。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `agent-input-presentation`：澄清「Composer 支持 Markdown 结构编辑」的 IME 与原生按键边界。

## Impact

仅调整共享 Composer 的键盘事件准入及其浏览器回归。沿用 assistant-ui 0.15.4 的受控 textarea、附件与发送链，不新增状态、计时器、协议或持久数据。

本次由外部开发工具施工；浏览器合成事件不等于原生输入法、真实 Provider Turn 或 Human Accept。相关 active Change `build-test-workbench`、`delegate-conversation-history-to-agents` 修改其他 Requirement，继续保持各自队列及恢复边界。
