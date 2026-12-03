## MODIFIED Requirements

### Requirement: Changes Rail 只为存在的 Change 分组保留区域

Changes Rail SHALL 从当前可展示的非 Terminal Change 查询结果投影 Change 分组。没有可展示的 Change 时 SHALL 不保留空的 Change 分组区域；Changes 总体分组 SHALL 继续可用。组间分隔线 SHALL 只在 Change 分组与总体分组同时显示时出现，并由“全局讨论”标题嵌入横线形成分界；标题两侧 SHALL 有中性横线，右侧横线延伸至末端折叠箭头之前，标题行与上方 Change 列表 SHALL 留出明显间距。标题与横线 SHALL 使用既有明暗主题文字及边线颜色，标题行 SHALL 沿用侧栏表面。整行 SHALL 继续由既有分组按钮处理点击和键盘折叠，不创建或选择 Session。查询中的反馈和查询失败信息 SHALL 保持可见，不得被空分组规则吞掉。

#### Scenario: 没有可展示的 Change

- **WHEN** Changes Rail 的查询结果不包含可展示的 Change
- **THEN** Rail SHALL 不渲染空 Change 分组，也 SHALL 不在总体分组上方或标题两侧显示组间分隔线或额外组间留白
- **AND** 总体讨论入口与既有总体 Session SHALL 保持可用

#### Scenario: 同时有 Change 与总体分组

- **WHEN** Changes Rail 的查询结果包含至少一个可展示的 Change
- **THEN** Change 分组和总体分组 SHALL 同时显示，并以嵌入“全局讨论”标题的横向分隔线区分两组，不叠加独立的组间顶边线
- **AND** 标题两侧横线、末端折叠箭头与上方留白 SHALL 在明暗主题和受支持的窄 Rail 中保持可辨认，标题行沿用侧栏表面
- **AND** 标题按钮 SHALL 保留点击、Enter、Space 折叠及当前 Session 选择语义

#### Scenario: Change 查询未完成或失败

- **WHEN** Change 查询仍在进行或返回失败
- **THEN** Rail SHALL 保留加载或失败反馈；只有已取得的可展示 Change 才可触发 Change 分组与组间分隔线
