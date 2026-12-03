# Scenario coverage

| Scenario | 证据 |
| --- | --- |
| 原生验收构建 Debug App | 模拟子进程验证 Debug 入口传递独立前端目录、`--debug`、原生验收附加 feature 和 Cargo 参数。`cargo tree --offline --locked` 确认启用开发自动化时包含两项 WDIO 插件。实际 Debug App 构建待验证。 |
| 正式桌面打包排除开发自动化依赖 | 模拟子进程验证 App 与 DMG 的 release 分派和后置产物检查。`cargo tree --offline --locked` 确认默认 macOS arm64 的普通及构建依赖排除两项 WDIO 插件，依赖项从 335 降到 317。实际普通 App 产物边界待验证。 |
