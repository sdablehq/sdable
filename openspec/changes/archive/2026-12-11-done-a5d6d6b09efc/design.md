| 位置 | 实现与取值 |
|---|---|
| Done | Core 按完成回执 presentedBasis.reviewBasis 中的结果与 requirementKey 取 approved、summary、reason 及绑定反馈。页签、正文和理由弹窗共用这份投影；原依据读取失败沿用诊断与重读。隐藏详情代码复核整行，历史报告沿用原入口。 |
| 材料列表 | 删除旧卡片渲染和专用样式，两个分组共用现有页签、摘要、详情与原件弹窗。类型图标为 DocumentTextRegular、CodeRegular、WindowConsoleRegular、ImageRegular。来源及采集者放在详情。 |
| 原件阅读 | 文本只显示 Markdown，终端只显示 xterm；移除两者的原文切换。实时日志和证据快照共用 xterm 默认配色，移除 Sdable 对前景、背景、选区及视口背景的覆盖。文本、代码、终端使用右上角 CopyIcon，保留复制反馈。 |
| 代码来源 | 沿用单文件及可选行范围，按结构化路径识别语言。历史证据 2 的路径只在注释中，沿用无来源片段展示。 |