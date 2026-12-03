---
type: Development Guide
title: 发布单元与发布意图
description: 说明如何核对 Sdable 的产品版本、判断变更的验证范围，并为选定的产品登记发布意图。
tags: [sdable, development, release]
status: stable
generated:
  by: codex
  at: "2026-11-25T10:41:58Z"
sources:
  - id: packages
    resource: ../../release-please-config.json
    title: 发布单元与版本更新目标
  - id: framework
    resource: ../../tooling/build/src/release/framework.ts
    title: 产品版本和变更影响检查
  - id: cli
    resource: ../../tooling/build/src/release/cli.ts
    title: 发布命令和首版筛选
---

# 发布单元与发布意图

每个发布单元在自己的 `package.json` 中声明 `sdableDelivery.id` 和版本。单元根目录还包含 `version.txt` 和 `CHANGELOG.md`。[^packages][^framework]

| 发布单元 | 产品根目录 | tag 格式 |
| --- | --- | --- |
| `app` | `apps/desktop/` | `v<version>` |
| `preview-web` | `previews/web/` | `preview-web-v<version>` |
| `preview-tauri` | `previews/tauri/` | `preview-tauri-v<version>` |
| `connector-catalog` | `connectors/catalog/` | `connector-catalog-v<version>` |

从仓库根目录运行 `pnpm release:check` 核对版本。检查会读取 Release Please manifest 中该产品的版本，缺少记录时使用登记的首版版本。App 还需与 `apps/desktop/host/tauri.conf.json`、`apps/desktop/host/Cargo.toml` 及根 `Cargo.lock` 一致。[^framework]

## 判断验证范围并登记发布意图

使用目标分支的比较基准运行 `pnpm release:impact <base-ref>`。输出中的 **Validation set** 列出受影响的产品，依据包括 workspace 依赖、原生目标和产品资源。**Selected release set** 列出由本次变更中的发布意图选中的产品。遇到无法归属的输入时，命令报告路径并失败。[^framework][^cli]

确定要发布的产品后，显式传入单元 ID。以下示例为 App 登记一次意图，运行前将 `BASE_REF` 设为比较基准，将 `CHANGE_ID` 设为本次变更的唯一短名。多个单元使用逗号分隔。[^cli]

```sh
pnpm release:mark "${BASE_REF:?}" "${CHANGE_ID:?}" app
git add -- "apps/desktop/changes/${CHANGE_ID}.json"
pnpm release:impact "${BASE_REF}"
```

将意图与对应的源码变更一起提交。发布 PR 从已提交的意图选取单元，首版 App 流程暂缓两个 Preview 的发布 PR。macOS 产物、签名及远端发布各有独立的验收步骤。[^cli] [macOS 发布准备](../release/macos.md)

[^packages]: [Release Please 配置](../../release-please-config.json)
[^framework]: [版本与影响检查实现](../../tooling/build/src/release/framework.ts)
[^cli]: [发布命令实现](../../tooling/build/src/release/cli.ts)
