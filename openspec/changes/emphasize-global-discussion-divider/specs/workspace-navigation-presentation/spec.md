## MODIFIED Requirements

### Requirement: Changes Rail 只为存在的 Change 分组保留区域

Changes Rail SHALL 从当前可展示的非 Terminal Change 查询结果投影 Change 分组。没有可展示的 Change 时 SHALL 不保留空的 Change 分组区域；Changes 总体分组 SHALL 继续可用。总是显示的“全局讨论”区域标题 SHALL 嵌入两条等宽中性横线；是否显示 Change 分组只决定标题行与上方 Change 列表的间距，不决定横线是否显示，标题行 SHALL NOT 附加折叠箭头。标题与横线 SHALL 使用既有明暗主题文字及边线颜色，标题行 SHALL 沿用侧栏表面。整行 SHALL 继续由既有分组按钮处理点击和键盘折叠，不创建或选择 Session。查询中的反馈和查询失败信息 SHALL 保持可见，不得被空分组规则吞掉。

#### Scenario: 没有可展示的 Change

- **WHEN** Changes Rail 的查询结果不包含可展示的 Change
- **THEN** Rail SHALL 不渲染空 Change 分组，也 SHALL 不增加组间留白；总体讨论标题两侧横线 SHALL 保持可见且等宽
- **AND** 总体讨论入口与既有总体 Session SHALL 保持可用

#### Scenario: 同时有 Change 与总体分组

- **WHEN** Changes Rail 的查询结果包含至少一个可展示的 Change
- **THEN** Change 分组和总体分组 SHALL 同时显示，并在两组之间保留明显间距，不叠加独立的组间顶边线
- **AND** 标题两侧横线、上方留白与无箭头呈现 SHALL 在明暗主题和受支持的窄 Rail 中保持可辨认，标题行沿用侧栏表面
- **AND** 标题按钮 SHALL 保留点击、Enter、Space 折叠及当前 Session 选择语义

#### Scenario: Change 查询未完成或失败

- **WHEN** Change 查询仍在进行或返回失败
- **THEN** Rail SHALL 保留加载或失败反馈；只有已取得的可展示 Change 才可触发 Change 分组与组间留白
