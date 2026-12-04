## 1. 通知展示与隔离

- [x] 1.1 在 ErrorNotificationPortal、ErrorNotifications 和通知样式统一普通 Portal 路径，核对页面、原生模态框及嵌套对话框的挂载、定位、焦点与关闭。
- [x] 1.2 隔离通知出口异常，用定向组件检查证明出口故障不会卸载 Projects；确认通知链路已移除 Popover 调用、属性及可见性选择器。

## 2. 原生验收

- [ ] 2.1 在 Safari 16.4 对应的 WKWebView 和当前版本，以安装后的 App 验证无通知时页面可用、普通页面报错可见、模态框内可展开、复制、关闭及继续操作。
- [ ] 2.2 在故障机或核实为同版本的 WKWebView 主动触发一次真实注册失败，记录系统及 WebKit 版本，核对呈现内容、剪贴板与原始诊断一致。关闭后再次操作 Projects，确认未自动重试。
- [ ] 2.3 运行 OpenSpec 校验、Scenario coverage 及相关组件检查；分别记录原生实测环境和浏览器检查结果。