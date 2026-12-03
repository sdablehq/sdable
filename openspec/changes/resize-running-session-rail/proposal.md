## Why

Running 区域的自动高度不能调整。运行分组较多时，Human 无法在 Running 与下方列表之间重新分配可见空间。

## What Changes

- 在展开的 Running 区域底边显示可拖动的横向分隔手柄，支持指针和键盘调整。
- 保留标题折叠、两个列表的独立滚动和初始自动高度。调整只属于当前展示实例。

## Capabilities

### Modified Capabilities

- `workspace-navigation-presentation`：Changes Rail 的 Running 区域支持手动调高。

## Impact

Changes Rail 的前端布局、交互和浏览器覆盖；无 Host、Core 或持久数据变化。
