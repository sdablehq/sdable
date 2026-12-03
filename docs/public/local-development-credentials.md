---
type: Development Guide
title: 本机开发凭据
description: 说明私有 staging Registry 凭据的项目内存放位置、显式使用方式与验证边界。
tags: [sdable, development, credentials]
status: stable
generated:
  by: codex
  at: "2026-10-16T09:33:01Z"
sources:
  - id: npmrc
    resource: https://docs.npmjs.com/cli/v11/configuring-npm/npmrc/
    title: npm configuration files
  - id: gitignore
    resource: https://git-scm.com/docs/gitignore
    title: Git ignore rules
---

# 存放位置

本机开发凭据放在项目根目录下的 `config/local/`，由根 `.gitignore` 排除。
私有 staging Registry 使用 `config/local/npm-staging/`：

| 文件 | 用途 |
| --- | --- |
| `read.npmrc` | 只读账号的 Registry 地址与认证配置。 |
| `ci.npmrc` | 发布、更新 dist-tag 所用账号的 Registry 地址与认证配置。 |
| `*.json` | 部署和验证记录；保留历史失败与后续复验结果，各记录以自身状态为准。 |

目录权限保持 `700`，文件权限保持 `600`。这些材料由本机使用者保管，
不放进 `.runtime/` 等可重建目录，也不进入 Git、App 资源或公开产物。

# 显式使用

从项目根目录验证只读身份：

```sh
npm --userconfig ./config/local/npm-staging/read.npmrc whoami
```

npm 的 `--userconfig` 指定本次命令使用的用户配置文件；认证项应限定到对应 Registry。[^npmrc]
发布操作显式选择 `ci.npmrc`，日常读取选择 `read.npmrc`。
此目录不会被 App 自动加载，也不会自动配置 CI；把文件放在这里不代表产品 staging 环境已经接通。

# 保管与验证边界

`.gitignore` 排除未跟踪文件，已被 Git 跟踪的文件不受忽略规则影响。[^gitignore]
本目录不随 clone 或新建 worktree 自动复制；需要另行配置所需凭据。
忽略规则不提供加密或备份，不使用强制暂存将凭据纳入 Git。

迁移后检查文件内容一致、权限正确、Git 未跟踪，并从新位置验证 Registry 身份与读取。
这些检查仅证明本机配置可用，不替代 App、CI 发布流水线、原生或真实 Agent 验证。

[^npmrc]: npm 官方文档说明用户配置文件选择与按 Registry 限定认证项的方式。
[^gitignore]: Git 官方文档说明忽略规则只影响未跟踪文件。
