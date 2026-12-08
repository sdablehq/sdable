## Why

当前生产构建需要手动触发，DMG 停留在临时 Actions artifact。维护者需要从版本草稿下载与已审候选对应的安装包。

## What Changes

在 release-verification/distribution 增加 App 安装包草稿交付要求。输入是一张已合入 main 的 App Release PR，其版本、合并提交和 CHANGELOG 能从仓库读取。交付到 GitHub Release 草稿，维护者完成安装验收后决定公开。