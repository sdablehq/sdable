# 拆分桌面 App 的 Debug 与正式打包入口

## Why

桌面 App 在 Debug 路径注册 WebDriver 插件，但普通 release 构建仍会编译两项插件依赖。原生验收也需要一个明确选择 Debug 构建的打包入口。

## What Changes

- 增加独立的 Debug App 打包入口，复用现有 Tauri 包装器，并供原生验收调用。
- 将桌面 Host 的 WDIO 与 WebDriver 插件改为显式开发自动化 feature 的可选依赖。
- 保持普通 App 和 DMG 打包入口及正式产物检查。

## Impact

- Affected specs: `release-verification`.
- 影响桌面 Host 和仓库自己的原生验收构建。外部 Tauri 项目的 Preview 接入独立维护。
