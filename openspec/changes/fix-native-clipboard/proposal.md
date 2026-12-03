# 修复原生窗口的诊断复制

## Why

原生 SDable 窗口的诊断复制发生 `NotAllowedError`。`ErrorCopyButton` 经共享 `copyText` 无条件调用 `navigator.clipboard.writeText`；Host 没有注册原生剪贴板能力。错误报告本身保留了 cause，但当前桌面写入仍依赖 WebView 的网页权限与用户激活规则。此前成功、这次被拒绝的具体触发原因尚未确认；本次按 Human 确认仅接通 Tauri 原生 `writeText`，不继续扩展历史拒绝原因调查。

## What Changes

- 所有既有文本复制入口继续调用 `copyText`；真实 Tauri 宿主使用官方原生 Clipboard 插件，浏览器环境继续使用浏览器剪贴板。
- 仅为主窗口授权原生文本写入；原生写入失败直接保留原失败，不自动重试或改走浏览器路径。
- 继续使用现有诊断序列化、错误报告、失败后可选文本和显式重试；只有写入完成才显示已复制。

## Impact

修改共享平台适配、插件依赖、Host 注册与窗口 capability。Current `error-reporting` 及 active `global-operation-error-messages`、`preserve-error-occurrence-identity` 的错误身份和恢复规则不变。真实网页 Preview 的受控页面剪贴板仍由其原 owner 管理；本次不变更该路径，不增加 Agent 读写系统剪贴板工具。
