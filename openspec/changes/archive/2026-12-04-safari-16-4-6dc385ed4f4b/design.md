## Decisions

- 基线由前端构建目标和组件库支持范围共同确定。Safari 17.0 新增的原生 Popover 提供顶层展示能力；通知已有可指定挂载容器的普通 Portal，足以在页面及活动对话框呈现错误。所有目标版本使用同一实现。[Base UI Toast](https://base-ui.com/react/components/toast) · [WebKit 17.0](https://webkit.org/blog/14445/webkit-features-in-safari-17-0/)
- 使用现有 Toast 队列与普通 `Toast.Viewport`。页面挂载到 body；模态框打开时挂载到最上层活动对话框内可交互的位置。保持顶部居中、窄屏操作可达、键盘焦点可用。切换挂载点保留通知身份。
- 移除通知封装的 manual popover 属性、ref/effect 中的选择器与 show/hide 调用，并移除对应的 CSS 隐藏规则。
- 将通知子树自身的展示异常隔离在出口，保留 Projects 页面和原业务结果。