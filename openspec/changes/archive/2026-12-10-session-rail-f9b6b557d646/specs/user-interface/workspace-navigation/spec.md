## REMOVED Requirements

### Requirement: Changes Rail 区域标题整行可点击
**Reason**: 两个区域的呈现和折叠可以由同一要求验收。
**Migration**: 将原有点击、键盘及选择语义合入「Changes Rail 区域标题使用统一样式」。

## ADDED Requirements

### Requirement: Changes Rail 区域标题使用统一样式

“全局讨论”和 Running SHALL 共用整行居中的区域标题，文字两侧各有一条等宽的主题边线。整行沿用无箭头的单一按钮与焦点目标，hover 或 focus 显示共享阴影。点击、Enter 或 Space 只切换本区域折叠并更新 aria-expanded，保留当前选择及其他分组的滚动位置。

#### Scenario: 有无 Change 均使用同一标题样式
- **WHEN** Rail 只显示“全局讨论”，或同时显示 Running 和“全局讨论”
- **THEN** 每个可见区域标题的文字 SHALL 对齐整行水平中点，左右横线可见且等宽。
