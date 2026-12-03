## MODIFIED Requirements

### Requirement: 详情卡片与页签共用内容边界

系统 SHALL 让 Detail 内容区中的页面卡片与 Board Draft Stage 卡片使用同一水平起点，并 SHALL 让 Detail 左右外边距共享同一 CSS 变量。

Detail 当前页面卡片 SHALL 消费 application-visual-system 的共享主题 card 表面与极弱轮廓（light 浅投影、dark 无装饰阴影），且 SHALL NOT 在当前页面卡片之后展示额外的灰色卡片形底板。

Tab 与所选 Tab 内容 SHALL 遵循同一外层水平边距。

Description Markdown SHALL 保持权威内容不变，并 SHALL 复用共享 Markdown 的相对标题层级。

Tab SHALL 使用共享语义字号与中等字重，不展示顶边；当前 Tab SHALL 使用 主题主文字色并在下方主横线上叠加粗短横线，未选中 Tab SHALL 使用 主题次要文字色且不展示额外横线。

Tab SHALL NOT 因 pointer hover 改变背景或文字颜色。

内容 SHALL NOT 重复展示已由 Tab 表达的标题，且内部页面 SHALL 保持小于外层容器的宽度。

Detail 页面文字 SHALL 使用共享语义字号与外观偏好。

Draft Git 检查 SHALL 仅在「定义」Tab 内作为独立 group 展示。

#### Scenario: Human 浏览 Change Detail

- **WHEN** Human 选择任一 Detail Tab
- **THEN** Detail 内容区中的页面卡片 SHALL 与 Board Draft Stage 卡片使用由同一 CSS 变量定义的水平起点，并 SHALL 以该变量统一左右外边距
- **AND** 当前页面卡片 SHALL 使用共享主题 card 表面和极弱轮廓（light 浅投影、dark 无装饰阴影），不增加局部阴影阶梯
- **AND** 当前页面卡片之后 SHALL NOT 展示额外的灰色卡片形底板
- **AND** Tab 和内容 SHALL 使用一致的水平内缩
- **AND** Tab SHALL 只保留下方分隔关系
- **AND** 当前 Tab SHALL 以主题主文字色和中等字重和主横线上的粗短横线表达选择
- **AND** 未选中 Tab SHALL 以主题次要文字色和中等字重展示且 hover 时不改变视觉
- **AND** 内容 SHALL NOT 再重复展示当前 Tab 的标题

#### Scenario: Cancelled 详情保留预览入口与文档阅读样式

- **WHEN** Human 打开 Cancelled Change 的 Detail
- **THEN** 顶层“预览”Tab SHALL 保持原位；无预览时按「Change 使用稳定的详情讨论预览工作空间」展示中性说明
- **AND** Description Markdown 的二级标题 SHALL 使用共享相对标题层级，且不得改写存储的 Markdown
- **AND** Detail 页面文字 SHALL 使用共享语义字号与外观偏好
