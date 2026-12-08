## Why
专项的成员归属、准备状态和依赖编辑需要在各自操作位置直接完成。当前画布重复列出连线，空专项在 Board 缺少入口，关闭栏占用标题上方一整行。

## What Changes
1. Board 上拖入或拖出 Change，确认后更新专项归属。最后一个成员移出后，活动专项在 Draft 列显示可打开、可投放的单行矮框。
2. 专项面板以 Change 同款 Ready 复选框承载批量准备。React Flow 与 Dagre 呈现从左到右的依赖图，节点只显示标题，直接在线上编辑关系。
3. 画布内右上角提供需确认的「检查 Spec」，画布外右上角仅在连线有实际差异时显示「保存」。底部右侧只放「放弃专项」。统一所有 Dialog 关闭图标的位置。

## Capabilities
- Modified: user-interface/change-board、user-interface/initiative-canvas、user-interface/status-and-dialog-reading。

## Impact
依赖现有专项归属、准备、放弃与检查契约。前端采用 React Flow、Dagre；桌面 Host/Core 提供空专项读取与原有带基准的事务写入。