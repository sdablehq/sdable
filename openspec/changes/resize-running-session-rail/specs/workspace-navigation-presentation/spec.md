## ADDED Requirements

### Requirement: Human 可调整 Running 区域高度

展开的 Running 区域 SHALL 在底部分割线处显示无需 hover 即可辨认的拖动手柄；hover、键盘焦点与拖动 SHALL 有可见反馈。Human SHALL 能通过指针上下拖动或键盘调整该区域高度；高度 SHALL 有上下限，为两个列表保留可滚动空间。手动调整前 SHALL 沿用自动高度；折叠时 SHALL 隐藏手柄，重新展开 SHALL 恢复当前展示实例中的手动高度。调整 SHALL NOT 改变活动成员、选择或排序。

#### Scenario: 调整 Running 区域高度
- **WHEN** Human 在展开的 Running 区域底部上下拖动手柄，或聚焦手柄后使用上下方向键、Home 或 End
- **THEN** Running 区域的底边 SHALL 在允许范围内跟随调整；手柄 SHALL 保持在底边，并提供可访问的横向分隔条语义及位置
- **AND** Running 和下方列表 SHALL 继续独立滚动，调整 SHALL NOT 触发 Change 或 Session 的选择、创建或排序
- **AND** 指针操作取消时 SHALL 恢复本次拖动前的高度，后续仍可拖动
- **AND** 标题折叠时 SHALL 隐藏手柄；重新展开 SHALL 恢复调整后的高度
