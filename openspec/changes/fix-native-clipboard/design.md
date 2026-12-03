# 设计与问题归集

## 本次修复边界与未确认原因

| 现象与触发条件 | 证据 | 已确认的实现边界与未确认原因 | 关联路径 |
| --- | --- | --- | --- |
| 原生窗口点击复制错误诊断被拒绝 | 用户诊断 `writeText@[native code]`、`NotAllowedError`；`ErrorCopyButton → copyText → navigator.clipboard.writeText` | 共享剪贴板适配无条件使用浏览器写入；本次修复该平台选择边界。此前成功、这次拒绝的根本原因尚未确认 | 诊断、主题、代码、路径、执行日志、本地日志、Preview 选中文本写入系统剪贴板 |

## 成熟方案与复用

采用 [Tauri 官方 Clipboard 插件](https://v2.tauri.app/plugin/clipboard/)，复用其原生执行、生命周期和 capability 模型，只开放 `clipboard-manager:allow-write-text`。WebKit 的 [Async Clipboard 说明](https://webkit.org/blog/10855/async-clipboard-api/) 描述了网页写入的用户激活限制；不通过网页权限放宽、延迟重试或隐藏 textarea 自动复制来处理原生宿主写入。

插件的 npm 与 Rust 依赖均固定为 `2.3.2`，兼容仓库现有 Tauri `2.11.5`；不在本次升级 Tauri、runtime-wry 或 Wry。

`copyText` 继续是唯一产品文本复制适配，`reportedOperation` 保留第三方原始拒绝并报告，`ErrorCopyButton` 继续拥有诊断序列化与 UI 恢复。用官方 `isTauri()` 判断真实宿主；仓库 `isDesktopShellAvailable()` 判断的是 IPC 是否存在，也用于浏览器 fixture，因此不能将模拟 IPC 误当成操作系统剪贴板能力。两者语义不同，不改动既有命令准入判断。

## 有限实施批次

1. 明确本 delta 与 Scenario coverage。
2. 共享 `copyText`、官方依赖、Host 插件注册和主窗口文本写入权限一并接通；调用方无需各自适配。
3. 定向验证原生路由、异步完成、失败保真、显式重试，以及浏览器原有路径；消费者验证原诊断仍完整可选且不提前宣告成功。

产品运行时不增加剪贴板读取、自动回退或自动重试。不新增业务状态、持久数据、错误分类体系或 Agent 参数。

## 证据边界

模拟 IPC 只证明前端路由和失败恢复；浏览器测试不等于原生系统写入。实际 Host 编译、原生窗口写入和操作系统回读分别记录，未执行的层次保持未验证。此工作由外部开发工具完成，不据此宣称 SDable 自托管、Human Accept 或发布。
