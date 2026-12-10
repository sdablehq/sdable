## Why

Changes Rail 的“全局讨论”与 Change 标题共用文字层级，已有浅灰底上的独立细线不足以突出分区。Human 已选择让标题嵌入横向分隔线，并增加组间留白。

## What Changes

- “全局讨论”标题始终嵌入“短横线、标题、伸展横线”，两侧横线等宽且不附加折叠箭头；Change 分组与总体分组同时显示时，上方留出 16px 间距。
- 使用既有主题的正文颜色和较强中性边线，标题行沿用浅灰侧栏背景。
- 没有可展示的 Change 时不增加组间留白；标题横线仍显示，保留查询反馈。
- 沿用整行按钮、键盘焦点、折叠状态、分页和 Session 选择。

## Capabilities

### Modified Capabilities

- `workspace-navigation-presentation`：细化“Changes Rail 只为存在的 Change 分组保留区域”的分界展示；复用“Changes Rail 按批展示可滚动的总体会话”的交互。

## Impact

只修改现有 Rail 样式及相应浏览器验证。`unify-discussion-session-selection` 的 Space、选择与侧栏表面规则，以及 `delegate-conversation-history-to-agents` 的会话投影继续适用。实现使用外部开发工具，浏览器组件验证不代表原生 App、真实 Provider、Human Accept 或 Current 推广。
