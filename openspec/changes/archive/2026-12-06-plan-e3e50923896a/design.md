## Decisions

1. 保留 create/edit 工具名和完整正文提交。官方 documents 为 proposal、design、tasks、specs；Sdable 增加可选 contexts。绑定 Change 的修订沿用该 Change 的工作流。外部入口在本阶段保留已有能力。
2. ProjectPlanVersion 保存 schemaBinding（名称、来源、版本、摘要及适用的模型身份）。准备及请求准入同时固定 materialCommit。规范化文件顺序，以完整原文、review 其余正文及绑定计算新版指纹。旧正文和原回执按原格式回读；旧绑定仅取可核实的历史依据。存储变更沿用 Project SQLite 的相邻迁移。
3. Settings 保存前显示旧名和新名，提示已有 Change 保留原工作流、共享 Current 可能产生语义差异。成功改变选择后，项目治理仅通知本项目的方案域。方案域更新工具定义和校验依据，下个有资格的 Turn 复用目录刷新；失败、同值保存和其他项目不触发更新。启动时从持久选择恢复。
4. 先识别原请求重放；新编辑先按 planId 核对精确身份，再解释正文。失配返回原身份和当前身份，提示切回或新建。登记与切换按项目准入排序，已登记请求回读原回执，持旧依据的未受理请求返回刷新提示。设置中的选择可先于 HEAD 更新，预演仍只消费绑定包及固定提交中的材料。
5. 已确认版本按原材料交付；第一方声明沿原路径发布，纯声明产生零个行为 R。现有证据和 Accept 规则沿用。

### Sdable 起草示例

在 Sdable 编写指引中展示以下 documents 节选；proposal、design、tasks 沿用原要求。只改已有域下的能力时，仅在 specs 提交对应 delta，省略未变的域声明。

```json
{
  "contexts": [
    {
      "context": "initiative-plan",
      "content": "name: 专项计划\nowns: 计划评审\nboundary: 记录评审意见\n"
    }
  ],
  "specs": [
    {
      "capability": "initiative-plan/reviews",
      "content": "## ADDED Requirements\n\n### Requirement: 查看评审意见\n系统 SHALL 展示已保存的评审意见。\n\n#### Scenario: 打开已有评审\n- **WHEN** 用户打开已有评审\n- **THEN** 展示已保存的意见\n"
    }
  ]
}
```