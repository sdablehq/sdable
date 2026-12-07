## Decisions

声明工具 sdable_create_initiative_plan 接收 title、description、target（create 或 revise 加 initiativeId）及适用目标分支，返回 initiativePlanId 和草稿版本。Host 固定 baseCommit。声明、续写和送审为不同操作。

现有 sdable_create_definition_plan（create_plan）在 review 同级增加可选 initiativePlanId 和 dependsOn。省略二者，继续原独立方案登记。给定草稿时 dependsOn 缺省为 []；根成员在固定基线上检查。非空列表引用同草稿成员，元素按已登记的 planId 或已有 changeId 识别类型，Host 固定实际版本。未给草稿却指定前序、跨草稿或目标分支不符时，写入前返回具体诊断。示例：{review: B, initiativePlanId: IP, dependsOn: [A的planId]}。

成功回执含 initiativePlanId、草稿版本、planId、versionId、实际直接前序版本及检查结果。失败回执含阶段、失败成员或能力、前序依据与具体诊断；本次新增成员和边一起提交或一起退出。修正后重提；已有成员通过 sdable_edit_definition_plan 提交新版本，按所属草稿重新预演。按来源 Session 可重读草稿及已提交的成员。

关联工具 sdable_link_initiative_plan_member 接收草稿、已有 Plan 确切版本或 Change、直接前序，经同一准入追加。送审工具 sdable_submit_initiative_plan 接收草稿及所见版本，检查完整图，返回可审阅的确切版本。一条专项 pill 对应一次可审阅提案，专项方案与执行专项的 viewButton、viewBox 各绑定自身身份。成员可展开，Human 在组级一次确认。普通 Plan、旧单项入口按其实际资格读取。