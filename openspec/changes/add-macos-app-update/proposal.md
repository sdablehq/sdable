# macOS App 更新

## Why

为 macOS 提供 Human 发起的可信更新，复用 Host 更新 owner 与退出/停止权威。App 更新与 Preview Bundle 分发独立。本任务是外部工具执行的 manual-governed 开发，不代表 SDable Ready、Human Accept 或发布。

## 2026-10-08 Current 收口

用户明确要求拆分检查和下载，并将最新实现推广到 Current。本轮合并了独立检查、候选下载、下载后等待 Human、活动范围确认及更新命令的安装未定恢复边界；保留原有 12 个 Scenario，新增 6 个。行为权威见 [Current](../../specs/app-update/spec.md)，执行证据见 [检查与下载验证](check-download-verification.md)。已推广的检查与下载 delta 已移除。

## What Changes

### 剩余 Proposed

- 新版启动统一完成业务前数据准备：共享启动 owner 已存在，但本 Change 的内部签名安装、外部渠道替换和失败恢复完整矩阵未在当前产物上重新验收；继续与 [存储收敛方案](../consolidate-storage-and-unify-upgrades/proposal.md)区分来源证据。
- 安装结果未定时，恢复全部正常业务入口前保持准入关闭并核验安装身份：当前更新命令会拒绝再次下载、安装，但 `UpdateFence` 析构仍释放一般业务准入；此更强保证没有推广。MODIFIED Requirement 保留完整 Current 文本，只附加此尚未实现的约束。
- 正式更新签名、Apple 签名/公证、公开 HTTPS 交付和任意 Provider 工具后代停止等历史验收缺口保持原记录，不因工程收口勾选为通过。

## 历史

2026-09-26 的 init 已实现部分由 `archive/2026-09-26-promote-landed-init-specs` 推广；2026-09-26 的 ready/启动准备方案当时仍为 Proposed。完整原始版本可从 init `c29425e68` 追溯。历史任务与失败证据不回写。
