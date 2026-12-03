## ADDED Requirements

### Requirement: 通知跨对话框关闭保持可用

错误通知 SHALL 沿既有通知 owner 保留诊断与交互。通知挂载容器因对话框关闭而移除时，显示层 SHALL 等待有效容器完成挂载，不对断开的节点调用原生 Popover 操作，不使业务页面因通知显示失败而清空。

#### Scenario: 安装失败后关闭进度并重试

- **WHEN** Agent 安装失败产生通知，用户关闭安装进度对话框
- **THEN** 通知 SHALL 保持可读，Agent 设置页面 SHALL 保持可操作
- **AND** 用户 SHALL 能通过现有候选检查与安装入口再次尝试，不需要重新加载页面
