# user-interface/first-use-guide Specification

## Purpose

TBD - created by archiving change change-55b8a265fd01. Update Purpose after archive.

## Requirements

### Requirement: 首次进入项目可完成工作环境配置

引导 SHALL 在可用项目工作区显示双栏弹窗，依次提供语言、Node.js、Agent 三页。Projects 保留原有入口。语言、Node 和 Agent 的读写、有效性与诊断由 Settings 背后的对应配置能力提供，两个入口读取同一保存结果。

#### Scenario: 选择语言并确认 Node

- **WHEN** 用户开始配置
- **THEN** 无语言偏好时默认英语，选中立即生效。Node 页展示当前可用入口的路径及已知版本，并提供「选择其他 Node.js…」切换候选或浏览文件；首次未配置时调用一次现有发现操作。未找到可用入口时可重试或手选，入口可用后可继续。

#### Scenario: 保存 Agent 后选择是否体验

- **WHEN** 至少一个 Agent 已连接且 Settings 已保存完整、可用的默认 Agent 和模型配置
- **THEN** 主按钮「下一步」进入看板引导；相邻的下划线文字操作「跳过引导」直接结束。跳过后工作区采用普通输入和导航。

### Requirement: 在真实会话中体验独立方案

Guide SHALL 只对本次项目及本次新建讨论的现有控件显示提示，按用户动作、已登记方案和实际创建结果推进。

#### Scenario: 从看板开始第一次讨论

- **WHEN** 用户选择「下一步」
- **THEN** 看板蒙层只允许激活现有「新建会话」按钮。打开空白 composer 后，气泡提供「填入示例」；英文按钮为「Insert example」。点击按当前语言填入可编辑的示例原文并收起蒙层，直接点输入框可自行输入。发送沿用正常操作。

#### Scenario: 一次请求产生两份独立方案

- **WHEN** 用户发送示例，请求分别拟定「项目简介」和「上手指南」
- **THEN** 两份真实方案按各自登记结果呈现，可用原 pill 分别打开、审阅和确认。任一方案实际创建 Draft Change 成功后提示看板。提示中的「了解」仅关闭该次气泡和蒙层。

#### Scenario: 离开引导会话

- **WHEN** 用户进入该讨论后切到看板、其他页面或另一会话
- **THEN** 在目标页面显示一次「希望 Sdable 能够帮助到你」并渐隐。查看或关闭本会话内的方案详情属于同一讨论；离开后的迟到结果按普通会话展示。
