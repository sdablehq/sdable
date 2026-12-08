## Why

贡献者目前要随源码提交产品标记并选择比较基准。只修改共享源码时，维护者可能找不到可审阅的产品候选。

## What Changes

在 release-verification/distribution 增加产品候选的生成和定稿要求。GitHub Pull requests 是日常入口，Actions 中的「准备发布」用于主动选择产品。候选审阅完成于 PR 合并。