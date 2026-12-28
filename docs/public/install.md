---
type: Installation Guide
title: 安装、备份与回退
description: 在 Apple Silicon Mac 安装 Sdable，并在旧项目升级前备份数据。
tags: [sdable, installation, backup]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
---

[English](en-US/install.md) · [文档首页](index.md)

# 安装

当前版本要求 **Apple Silicon Mac 和 macOS 14 Sonoma 或更高版本**。可在苹果菜单的「关于本机」中查看。仍在使用 macOS 13 或更早版本时，请先升级系统，再替换现有应用。

1. 在 Apple Silicon Mac 打开[最新正式版](https://github.com/sdablehq/sdable/releases/latest)，从 Assets 下载以 `_aarch64.dmg` 结尾的文件。源码压缩包供开发者使用。
2. 如需校验，在终端输入 `shasum -a 256` 和空格，拖入下载的文件再回车。逐位比对发布页的 SHA-256，如有差异请停止安装并重新下载。
3. 打开已签名并通过 Apple 公证的镜像，把 **Sdable** 拖入「应用程序」，推出镜像后从「应用程序」启动。
4. 添加本地 Git 项目。应用内置 Git 和 OpenSpec，使用 OpenSpec 时需自行安装 Node.js 22.20.0 或更高版本。自动检测失败时可手选可执行文件。使用会话前按引导配置 Agent。

# 界面语言

从 0.2.1 起，项目列表和引导沿用同一语言。已保存的选择优先，没有有效偏好时，中文系统显示简体中文，其他语言显示英文。可在引导或「设置 → 通用」中修改。

# 更新与回退

旧版用户请先手动安装 0.2.3 或更高版本。此后可在「设置 → 关于」查看新版说明、下载更新并选择重启时间。**从 0.1.0 升级时，请在首次打开旧项目之前退出 Sdable。** 备份项目仓库与未提交的改动。若使用正式版默认目录，还要将整个 `~/Library/Application Support/com.sdable.desktop/` 私下另存一份。其他位置的数据随对应项目一起备份，并确认备份可读。单独克隆 Git 仓库无法保留本地会话和数据库。

首次打开旧项目时数据库会升级到布局 18。0.2.0 和 0.2.1 的布局相同。替换「应用程序」里的旧版后，在「设置 → 关于」确认版本，重开项目并核对内容。

回退到源码预览版前，先退出应用并另存当前状态。使用旧版构建和与之匹配的**升级前备份**。旧版无法读取已升级的数据库，恢复旧备份也不会带回之后的修改。请勿在公开问题中上传备份。

[应用更新日志](../../apps/desktop/CHANGELOG.md) · [从源码构建](../../README.zh-CN.md#从源码构建)
