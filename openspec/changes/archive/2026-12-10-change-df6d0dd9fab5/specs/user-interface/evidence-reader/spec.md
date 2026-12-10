## MODIFIED Requirements

### Requirement: Evidence 按类型共享内容与明确阅读方式

系统 SHALL 对 text、code、terminal、image Evidence 共用类型渲染，并明确区分摘要、完整阅读与原始内容。当前原件 SHALL 通过既有受控读取获得，历史正文 SHALL 使用已核验的当时材料。内容渲染 SHALL 不改变 Evidence 来源、contentHash、Binding、限制或 Requirement 结论。面向 Human 的主摘要 SHALL 直接读取领域契约的 summary；完整原件阅读不保留截断预览模式，也不从原文生成 summary。摘要、绑定与验收结论由证据所属域发布。

#### Scenario: 四种类型的摘要与完整阅读

- **WHEN** Human 在 Requirement 中读取 Evidence 摘要，并打开原始材料
- **THEN** 文本阅读 SHALL 使用相同 Markdown 规则，代码 SHALL 以只读编辑器样式呈现，标示已知路径及实际行号，历史片段缺少来源时采用片段内行号；终端 SHALL 以只读终端显示控制序列并可切回原始输出；图片 SHALL 保持比例并可放大；默认摘要 SHALL 使用已提交 summary；Requirement 中的原件入口 SHALL 一次直达完整阅读，不保留截断预览及二次查看步骤，不从原文反推主摘要
- **AND** 完整阅读 SHALL 不截断；即使高亮、终端回车覆盖或清屏，代码和终端的复制原文 SHALL 与已保存的片段一致

#### Scenario: 切换材料时旧读取晚到

- **WHEN** Human 从一个 Evidence 切换至另一个，或切换 Project 或 Change
- **THEN** 当前原件读取 SHALL 绑定 Project、Change、Evidence 与可用内容身份；旧成功和旧失败 SHALL 不覆盖当前材料
- **AND** 仅选中内容 SHALL 触发读取，共享读取逻辑 SHALL 不引入跨项目的无界全局缓存

#### Scenario: 原件失败与重试恢复

- **WHEN** 原件读取失败、内容为空或图片无法显示
- **THEN** 各入口 SHALL 提供一致的可读反馈；可重试失败 SHALL 保留显式重试路径，成功重试后恢复内容
- **AND** 空内容 SHALL 不伪装成加载中，失败 SHALL 不以摘要或其他材料替代成功原件

#### Scenario: 阅读证据不改变证明结论

- **WHEN** Human 切换阅读方式、展开完整内容或浏览历史材料
- **THEN** 来源、适用理由、限制、当前或历史标识 SHALL 保持，并沿用原 Requirement 关联
- **AND** SHALL NOT 因阅读触发接纳、返工、复核或 Human Accept

#### Scenario: 在运行页继续阅读同一来源的输出
- **WHEN** Human 阅读运行页的增量日志，或打开一份已保存的终端证据
- **THEN** 两处 SHALL 呈现相同的终端输出语义。运行页按来源追加，支持暂停、恢复、搜索与跟随；证据页一次装入保存的快照，仅展示原件阅读操作。
