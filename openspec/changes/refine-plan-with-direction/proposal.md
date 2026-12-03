## Why

点击完善方案会立即发送固定请求。Human 需要能在首条输入里说明希望调整的方向。

## What Changes

- 完善方案打开带可选多行输入的弹窗，确认后才开始讨论。
- 调整方向附在同一条完善请求正文中；留空沿用默认请求，继续使用原讨论准入与恢复路径。

## Capabilities

### Modified Capabilities

- `change-workspace-presentation`：完善方案的确认、输入和提交。

## Impact

Change 的 Definition 入口与首条讨论消息。继续由既有 `refinePlan` 路由和 Session 投递处理。
