# managed-toolchain/git-runtime Specification

## Purpose

TBD - created by archiving change git-5d5c22bf8c0c. Update Purpose after archive.

## Requirements

### Requirement: 已安装的桌面应用交付可独立运行的 Git

桌面应用 SHALL 随 macOS arm64 安装包交付一份固定来源和版本的 Git 运行资源。Host SHALL 能从当前应用资源根取得同一交付物的身份、主程序绝对路径及所需配套资源位置。所有项目共用该应用版本的资源。

#### Scenario: 从已安装应用定位并运行 Git

- **WHEN** 在最低目标 macOS 上安装签名 App，在无 Homebrew、系统 Git 不参与的环境中从应用位置解析 Git
- **THEN** 包内 Git 接受 `--no-lazy-fetch`，可在临时目录初始化仓库、写入基线提交、创建分支 worktree 并移除它
- **AND** 所需辅助程序、模板和动态库均可从交付目录或目标系统解析，worktree 列表与清理结果一致

#### Scenario: 安装位置变化后重新解析

- **WHEN** 签名 App 位于另一个受支持安装位置并重新启动
- **THEN** 资源模块 SHALL 从新位置返回同一发行身份及可用路径，后续项目共用此次安装的 Git

#### Scenario: 准备失败后重新交付

- **WHEN** 上游资产摘要不符，或安装包中所需的辅助程序、链接或签名缺失
- **THEN** 对应准备或安装包检查 SHALL 报告具体资产及原因，并拒绝该产物
- **AND** 恢复匹配的输入后可重建并通过同一检查
