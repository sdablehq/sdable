## ADDED Requirements

### Requirement: 全部方案验收项和证据只属于 latest

方案验收清单 SHALL 由该方案 latest 中完整结果 Spec 经 canonical Official JSON projection 得到的全部 Requirement/Scenario 得出。证据、验证结论、复核和 Candidate SHALL 绑定其方案版本；只有 latest 且经 Human 确认的版本及其证据 SHALL 可用于当前 Ready/Accept。该版本中全部适用验收项 SHALL 按既有证据规则完成，不计算条目增删范围，不跨版本匹配或继承通过状态。新版本即使只有标题变化或含相同验收项，旧版证据 SHALL 不计入。新版本缺失的条目 SHALL 不再属于当前清单。

本规则 SHALL 替换方案依据部分原有的语义相同复用、字段差量判断和未确认新版不影响旧交付资格的规则。latest 登记时旧版 Ready/Candidate 的当前资格 SHALL 失效，新版须经自身确认和验证才能再次成立。代码材料、实际测试结果、Git 集成、明确 Human Accept 继续由原 owner 决定；空 Spec 清单 SHALL 不自动授予 Ready 或 Accept。

#### Scenario: 同名条目跨版本失效
- **WHEN** V1 的验收项已通过，包含完全相同条目的 V2 成为 latest
- **THEN** 当前清单 SHALL 来自 V2，V1 的通过状态 SHALL 不计入；V2 确认且其全部项取得本版证据后才可形成新的交付资格

#### Scenario: 删除条目和空清单
- **WHEN** latest 的完整结果删去一个条目或没有 Spec 验收项
- **THEN** 当前清单 SHALL 精确反映结果，不追踪被删除条目的验证义务；其他既有交付条件仍须成立

### Requirement: 过期版本操作在生效边界拒绝并指向 latest

MCP、UI、后台验证和恢复中的版本相关操作 SHALL 使用已读取或由所属执行绑定的版本依据。读取 SHALL 返回 latest 及其版本引用；携旧版引用的业务读写 SHALL 返回明确的版本过期结果与最新版本阅读方式，不执行旧业务操作，不自动把旧参数改投新版。Agent 可从读取结果使用版本，Host 可推导的所属身份 SHALL 自动绑定。

latest 发布与确认、证据接纳、Ready、Accept 的生效 SHALL 复用所属一致性边界串行判定。旧操作先提交时其回执保留真实效果；新版先发布时旧操作不再取得新的业务效果。已提交外部效果和结果未知请求 SHALL 沿原回执核对结算，不能把过期当作未执行并再次操作。停止、清理和旧请求结果核对 SHALL 继续使用原身份，不能因过期失去收束能力。

#### Scenario: 请求在执行期间过期
- **WHEN** 操作读取 V1 后运行，V2 发布先于该操作的业务结果接纳
- **THEN** 旧确认、证据、Ready 或 Accept SHALL 不生效，MCP SHALL 返回版本过期与读取 V2 的提示；后台结果不能提升 V2 资格

#### Scenario: 已提交效果的响应丢失
- **WHEN** V1 操作已提交但响应丢失，随后恢复或 latest 更新
- **THEN** 系统 SHALL 沿原回执核对原效果并报告真实版本，不重复外部效果、不把旧成功当作新版成功，资源收束仍可完成
