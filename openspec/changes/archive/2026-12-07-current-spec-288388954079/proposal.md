## Why

Accept 预检在 Context 校验中为取得能力 ID 读取工作区项目清单；清单缺失导致规范读取中断。直接前序为空。

## What Changes

按能力 ID、指定文档和完整基线读取 Current Spec，将项目清单读取收回项目管理入口。

## Capabilities

### Modified Capabilities

- `spec-catalog/current-projection`

## Impact

Core 复用现有 Spec 路径发现、定位和正文读取。Context 校验与快照写回枚举能力 ID 和逻辑路径；浏览列表读标题；Session 按关联键取已有正文；归档按目标能力回读并校验非空。