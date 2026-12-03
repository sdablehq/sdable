## MODIFIED Requirements

### Requirement: 多方案关联经相邻数据库转换保留原记录

Project 数据库 SHALL 通过 StorageUpgradePackage 登记唯一的相邻布局转换（本次准备基础为 53，提升到 54），以承载方案从 Session 单值到 Project 拥有的多方案集合。本次转换 SHALL 接续已有 40→53 连续步骤，包含 48→49 的 retired-session-blockers、49→50 的 dispatch-duration、50→51 的 part-categories、51→52 的 observed-part-order 与 52→53 的 independent-cleanup，SHALL NOT 覆盖、重编号或合并改写既有迁移。转换 SHALL 移除 `definition_plans.session_id` 唯一约束，增加按 Session 的普通查询索引和稳定创建顺序，并持久记录放弃/终态事实；既有每个 Session 的单一方案 SHALL 转换为该 Session 的一个方案条目，保留原 plan ID、来源 Session／Turn／请求、正文、fingerprint、版本绑定、准备材料、校验事实、Human 决策、保存命令与回执。

转换 SHALL 复用既有停写、备份、事务、回滚来源、提交后回读和原请求恢复边界；正常业务入口 SHALL 只使用新合约，删除按 Session 隐式选稿的旧路径，不保留双写、自动兼容或静默回退。新项目 SHALL 直接使用当前格式；旧程序 SHALL 按既有版本隔离拒写新数据。方案归属 SHALL 依据 layout-53 已持久化的 Session 单一方案及精确 proposal 关联确定。可证明方案归属的历史版本缺少准备绑定时，转换 SHALL 保留版本与未知绑定状态，沿用原确认资格及已接纳保存命令的恢复依据。无法证明唯一方案归属、已有准备绑定冲突或保存命令关联不一致的旧记录 SHALL 保留原件并阻塞所属转换，不按时间、标题或内容相似猜测。

#### Scenario: 升级已有的单方案 Session

- **WHEN** 经既有迁移链到达真实 layout-53 的受支持 Project 数据库包含一个 Session 的单一方案、多个版本、准备绑定和已接纳保存命令
- **THEN** 53→54 转换 SHALL 建立该 Session 的一个方案条目，保留原 plan ID、全部版本、材料、校验和保存回执
- **AND** 新方案集合 SHALL 使用稳定顺序和 Session 索引；旧隐式选稿入口 SHALL 不可达

#### Scenario: 转换中断与响应丢失

- **WHEN** 转换在提交前失败，或提交后回读／响应中断
- **THEN** 前者 SHALL 不留下部分唯一约束变更或顺序回填，后者 SHALL 读取正式版本与关联并续结同一请求
- **AND** 再次启动 SHALL 不重复分配方案 ID、不重复转换已提交步骤或改变原业务结果

#### Scenario: 方案归属明确但历史准备绑定未知

- **WHEN** layout-53 的历史版本能经原 Session 单一方案确定唯一归属，但没有持久准备绑定
- **THEN** 53→54 转换 SHALL 保留原方案及版本身份、正文、已知材料、校验、Human 决策、保存命令及回执，并保持准备绑定未知
- **AND** 历史版本 SHALL 保持原确认资格，已接纳保存 SHALL 沿原命令和回执恢复，转换 SHALL NOT 补造准备、确认或保存事实

#### Scenario: 无法精确归属的旧记录

- **WHEN** 旧数据库无法证明方案与 Session 的唯一归属，已有版本绑定与原方案、准备请求或材料冲突，或保存命令关联无法证明
- **THEN** 系统 SHALL 保留原件、备份与具体诊断并阻塞所属转换
- **AND** SHALL 不按时间邻近、文本相似或当前最新稿猜测方案关系

#### Scenario: 新项目与升级路径到达同一格式

- **WHEN** 新版分别新建 Project、升级受支持来源并再次打开
- **THEN** 两条路径 SHALL 到达同一多方案数据合约；升级 SHALL 保留真实来源与备份，新建 SHALL 不伪造历史迁移
- **AND** 旧程序写新数据 SHALL 被既有版本隔离拒绝

#### Scenario: 已登记历史步骤保持唯一连续

- **WHEN** 本次准备基础已有布局 53，且 48→49 已登记为退役 Session blocker 的真实转换
- **THEN** 多方案布局 SHALL 仅通过新的 53→54 相邻步骤接续，原 40→53 链的身份、顺序及业务结果 SHALL 保持
- **AND** 若后续准备基础变化 SHALL 重新核对来源并修订差量，不占用已有步骤、不以冲突中的旧布局冒充已支持来源
