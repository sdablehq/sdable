# user-interface/runtime-settings Specification

## Purpose

在 Runtime 设置页呈现可选的 Node 运行时与应用内置的 OpenSpec 版本，分别保留配置和只读展示的职责。

## Requirements

### Requirement: Runtime Settings 区分可配置基础与固定工具事实

系统 SHALL 将 Human 可选择的 Node Runtime 与应用内置的 OpenSpec 分别呈现为 Runtime Settings 的内容主题。应用内置的 OpenSpec SHALL 仅作为固定只读版本事实呈现，使用统一只读分组外框，且 SHALL NOT 暗示可选择或可变更。Node 候选卡片 SHALL 在有无展示版本时保持稳定的信息位置，且选中强调 SHALL NOT 超出卡片边界而被滚动容器裁切。

页面 SHALL 读取交付元数据中的固定版本。

#### Scenario: Human 查看 Runtime Settings

- **WHEN** Human 打开 Settings 的 Runtime 页面
- **THEN** 页面 SHALL 不重复展示 Runtime 导航标题，并将 Node Runtime 作为带说明和候选项的内容标题
- **AND** OpenSpec SHALL 在 Node 配置分区之外以具名圆角分组展示，并以只读条目展示版本和内置状态
- **AND** Node 候选卡片 SHALL 始终将路径置于底行
- **AND** 最左侧候选卡片的选中强调 SHALL 完整可见
- **AND** 界面 SHALL NOT 提供 OpenSpec 选择或变更操作

### Requirement: 运行候选的选择与目录查看各有独立目标

Runtime 设置 SHALL 以所选入口和已有必要发现结果呈现 Node 列表。打开、重挂或换页只读既有状态，显式刷新、选择文件、选择候选和打开父目录分别归属各自操作。

#### Scenario: 重读、选用或打开候选目录

- **WHEN** 已配置程序、缺少展示版本或点击候选的目录按钮
- **THEN** 刷新在左，新增在右；候选按行区分版本、较小的截断路径和可看全的原值，选中标记在行内。有版本仅一个 v 前缀。无展示版本也可选择真实入口，忙碌时防重复，执行不另设最低版本门禁。打开目录仅请求本行程序的父目录，不同时选择，不提供自动回退。失败保留原选择及显式重试。
