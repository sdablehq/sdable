# 修复 Agent Intents 发布清单的来源连接

## Why

App 打包校验从实际可执行文件读取清单时，`app.agent-intents` 声明支持 `managed:3`，但唯一相邻步骤的来源为数字 `3`，导致 `Missing or ambiguous migration step`。发布基线的当前版本也是数字 `3`，必须在支持来源中显式覆盖。

## What Changes

在 Host 清单生产者中，复用已有 JSON 适配器的 `managed_source.version`，共同生成支持来源和相邻步骤起点；目标来自适配器 identity。既有导入来源、步骤身份、转换、版本和发布锁保持原合约。把仅检查条目数量的邻近测试改为验证每个支持来源具有唯一可达链。

## Capabilities

无新增产品语义，采用 `skip_specs: true` 记录恢复既有合约的实现修复。复用 [storage-compatibility Current](../../specs/storage-compatibility/spec.md) 的“迁移步骤不可变且随拥有格式的发布物交付”，并遵守 [remove-source-fingerprint-gates active delta](../remove-source-fingerprint-gates/specs/storage-compatibility/spec.md) 的历史审计边界。无需修改或推广 Current。

## Impact

仅修改 Host 兼容性清单投影及其邻近测试。不修改数据转换、正常业务读取、迁移回执或 `release/storage-compatibility-lock.json`。实际验证与未覆盖范围见 [验证记录](verification.md)。
