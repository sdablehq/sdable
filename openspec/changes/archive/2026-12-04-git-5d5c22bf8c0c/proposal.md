## Why

项目接入、读取已提交材料和管理 worktree 都需要行为一致的 Git。桌面产品需要拥有这项依赖的来源、运行布局和更新周期，使用户安装 App 后即可使用。

## What Changes

新增 `managed-toolchain/git-runtime`。桌面构建消费锁定的发行输入，产出可随 App 移动和签名的 Git 目录。运行时定位模块以当前应用资源根为输入，将有效入口交给现有 Host Git owner。此关系复用工具链向执行工作区交付受管材料的既有合约。

## Capabilities

### New Capabilities

- `managed-toolchain/git-runtime`：桌面应用交付可独立验证、按安装位置解析的 Git 资源。

## Impact

本项交付供所有项目共用的运行资源和定位接口，由桌面构建及安装包检查独立验收。消费方接线由《Host 统一使用随包 Git 执行项目操作》承接。