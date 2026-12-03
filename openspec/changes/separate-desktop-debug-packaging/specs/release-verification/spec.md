## ADDED Requirements

### Requirement: 桌面 Debug 与正式打包隔离原生自动化依赖

桌面 App SHALL 提供独立的 Debug 打包入口。Debug 打包与仓库的桌面开发入口 SHALL 显式选择原生自动化 feature。普通 App 和 DMG 打包 SHALL 使用 release 构建，其默认原生依赖图 SHALL 排除 WDIO 与 WDIO WebDriver 插件，并继续执行正式产物检查。

#### Scenario: 原生验收构建 Debug App

- **WHEN** 开发者或原生验收调用桌面 Debug App 打包入口
- **THEN** 构建 SHALL 启用开发自动化 feature，并使用独立的前端与 App 产物目录
- **AND** 原生验收 SHALL 能同时选择用例所需的额外 feature

#### Scenario: 正式桌面打包排除开发自动化依赖

- **WHEN** 正式入口构建普通桌面 App 或 DMG
- **THEN** release 依赖图 SHALL 排除 WDIO 与 WDIO WebDriver 插件
- **AND** 流程 SHALL 检查正式 App 产物
