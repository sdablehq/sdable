## Decisions

InitiativePlan 保存 id、组内整数 version、title、description、target、destinationRef、baseCommit 与 members。target 取 create，或 revise 加 initiativeId。Host 解析目标引用并固定提交。项目归属由所在库确定。空草稿立即返回 initiativePlanId，显式送审在专项 3 交付。

members 以带类型的成员引用为键，值固定 planId/versionId 或已有 changeId 对应的确切 Definition 依据，以及组内直接前序 dependsOn。相同成员在同一版只出现一次。A→B→C 中 C 仅声明 B；按键读取 B、A 和各自版本，访问范围限于可达祖先。根节点的前序为空。

草稿变动形成可回读的候选版本。关系保存校验目标存在、同库和无环。读取候选前序支持尚未写入的 C；此时读操作接收草稿及请求中的直接前序。并发变更和请求重放沿用项目事务与操作身份。复用 Project Plan 的版本读取和项目 SQLite 升级链。