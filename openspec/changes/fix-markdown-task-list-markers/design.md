## Context

根因清单：

| 现象与触发 | 证据 | 责任与受影响路径 |
| --- | --- | --- |
| 任务项前同时有圆点和方框 | `react-markdown + remark-gfm` 只生成一个 li/input；源码没有 task-list-item 样式 | 共享 Markdown 呈现；MarkdownView 文档链与 AssistantMarkdown 消息链 |
| 长任务后续行落到方框下面 | checkbox 是普通内联内容，没有为标记保留独立列 | 同一任务项布局 |
| 嵌入详情表单时方框可能拉伸 | `.detail-section input` 设置 width:100% 和 padding，li 设置 flex | 同一任务项样式需要拥有其内容布局及 checkbox 尺寸 |

## Decisions

复用 GFM 已产生的 `task-list-item`、原生 disabled checkbox 与两条既有 React 渲染链，不引入解析器、任务实体或完成命令。MarkdownView 与 AssistantMarkdown 使用同一共享样式作用域。任务项保留列表元素，以只读方框占据预留空间，正文和后续段落使用同一左边界；只覆盖任务项及其直接 checkbox，不清除整个 ul 的标记。

成熟方案依据：[remark-gfm](https://github.com/remarkjs/remark-gfm#use) 与 [micromark GFM task list HTML/CSS](https://github.com/micromark/micromark-extension-gfm-task-list-item#css) 将语法转换与展示样式分开，并输出 disabled input。沿用该结构，仅补当前应用的布局；不引入整套第三方 Markdown 主题。

两个 React 入口各自保留原有职责：普通文档接收 content；聊天依赖 assistant-ui 消息和流式上下文。统一的是无状态样式，不合并它们的生命周期。

## Verification

先用生产组件及生产构建样式复现圆点仍为 disc，再验证单方框、来源 checked/disabled 属性、普通及嵌套列表、多段任务、代码文字、长文换行、明暗主题、窄屏大字和来源更新。沿用现有 Markdown、文档外链及 Scenario Catalog 检查；记录命令和结果。回归失败时按共同样式边界处理，不向各页面追加补丁。

不存在新增异步操作或恢复协议；本次恢复验证为来源更新、页签切换及重新加载后的确定性呈现。原生 App 和真实 Provider 证据独立记录。
