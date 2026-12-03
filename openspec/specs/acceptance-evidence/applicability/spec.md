# acceptance-evidence/applicability Specification

## Purpose

按成功 Ready 请求和封存的复核引用检查原验收依据是否仍适用，并保留历史结果及具体原因。进入验收或从效果回执恢复时，各入口均能回读原消息、规则身份和未证明范围。

## Requirements

### Requirement: 原候选决定可用于验收的固定依据

证据域 SHALL 沿同一 Change 和 Attempt 的成功 Ready 请求找到精确 Candidate，按其固定的 Review 来源、策略、输入与结果检查当前适用性。按 Requirement 身份提供逐项正式判断、理由、已有摘要及所选 Binding 的限制，连同完整提交说明供 Human 检查并决定。读取与封存均不形成 Human Accept；Human 明确接纳时由 Change Authority 绑定当次呈现的 Candidate 与依据。

#### Scenario: Human 查看仍有证明缺口的封存候选

- **WHEN** 封存候选的逐项复核仍记录未证明范围或不满足的承诺，Human 打开验收材料
- **THEN** 按原 Requirement 显示其实际结论、正式理由及对应材料的已知限制；无相关材料时保留缺口。查看或关闭材料不提交接纳；Human 单独明确 Accept 时沿用这份固定依据，保留各项原结论。

#### Scenario: 同一语义输入曾有多个结果

- **WHEN** 重启后多个策略或多个请求有相似的消息或材料
- **THEN** 依成功回执和封存引用返回原 Review 的身份、结论和限制，不按 Session 排序替换。原来源不符或候选不唯一时给出具体原因。

#### Scenario: 仅应用版本或当前规则升级

- **WHEN** 既有 Ready 绑定的正式结果与当前语义输入仍匹配
- **THEN** 保留原规则和结论，历史缺失的摘要保持未知；历史缺少精确消息时只供回读，限制新的 Accept。

#### Scenario: 原候选的材料已变化

- **WHEN** 原材料、Attempt、已确认冻结要求、所选材料、相关 Human 意见或本次消息改变
- **THEN** 返回具体失效原因，原 Candidate、Review、Evidence 和请求仍可回读。原图只读、曾通过的界面摘要及旧消息均不授权新材料。

#### Scenario: 仅首次全量语义指纹或目标侧发生变化

- **WHEN** 原 Candidate 和精确 Review 仍适用，但全量 Spec 或 Principle 与首次冻结时不同，或目标分支独立前进
- **THEN** 返回原依据的真实适用性；目标准备和 Git 合并结论单独提供，不产生组合材料的代码复核或新的证明。

#### Scenario: 原计划在材料效果之后恢复

- **WHEN** 已明确接纳的归档或提交有可核验的执行回执
- **THEN** 供恢复方回读原呈现依据及完整消息；原效果造成的材料变化不要求重新证明，归档、提交等首次材料变换尚未发生时，即使停止 Session 等步骤已有回执，恢复方仍须用当前材料核对原呈现依据。
