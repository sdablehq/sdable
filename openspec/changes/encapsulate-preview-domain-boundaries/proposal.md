# Encapsulate Preview domain boundaries

## Why

已有 Catalog、Registry、运行 owner 和 Capture 文件恢复没有贯穿所有接口。启动预检仍解释保存时版本、断边仍重新保存配置、Capture 正式登记仍依附 Binding。当前基线已筛选当前 Preview 目标，本次复用并验证该规则。

## What Changes

- 配置意图、依赖关系、运行、安装与截图分别通过所属边界操作。
- 新运行解析当前活动材料；历史版本可读，不决定新启动。
- Capture 迁为 Attempt 归属的独立登记，读取和恢复不要求当前 Binding。
- 交付 Runtime 11→12 与 Project layout 8→9 实际转换，保留原身份、原件和证据基点。

## Impact

Affected specs: service-configuration, workspace-runtime, preview-runtime, managed-component-delivery, storage-compatibility.

协调 clarify-preview-runtime-configuration 的历史截图保存方式及 complete-attempt-runtime-lifecycle 的 Capture 恢复实现。保留冻结空目标、默认资格、资源清理、Bundle 占用和 Evidence 责任。

用户授权 Spec、独立 worktree、sol-6.1 编码、独立 CR、修复与合并 init。本次不自动推广 Current，不代表产品内 Definition 确认、Ready、Human Accept 或发布。
