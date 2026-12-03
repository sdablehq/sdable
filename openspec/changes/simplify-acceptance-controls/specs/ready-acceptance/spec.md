## MODIFIED Requirements

### Requirement: Ready 支持精确 Candidate 的批量返工意见

Human SHALL 仅通过 Ready 的既有返工入口，在弹窗统一暂存和修改可选整体意见，并一次性提交 Rework；Requirement/Evidence 区域 SHALL NOT 提供独立意见编辑或保存入口。已有逐项 Requirement 意见 SHALL 在弹窗按原编号只读展示，保存和提交 SHALL 原样保留其内容与归属，不自动转写整体意见或开放新的逐项编辑。草稿 SHALL 绑定精确 Candidate 并可在重启后恢复；保存 SHALL NOT 改变 Stage。编辑中或已保存但尚未提交 Rework 的意见 SHALL NOT 单独阻断 Accept。只有 Human 明确提交 Rework 才 SHALL 触发返工；明确 Accept SHALL 沿既有验收合约处理当前成果，不要求 Human 清空意见，也不得为放行 Accept 删除已保存的意见。已保存意见 SHALL 保留原 Candidate 归属和可读记录，不自动提交 Rework、改变 Requirement 结论或推断新的承诺。

#### Scenario: 保存和恢复多条意见

- **WHEN** Human 在返工弹窗统一填写并保存多条不足，或已有逐项意见时修改整体意见，随后离开或重启
- **THEN** 整体草稿及已有逐项意见 SHALL 完整保留，Change SHALL 仍为 Ready；再次打开返工弹窗可继续编辑整体意见并读取已有逐项意见

#### Scenario: 一次性提交与重试

- **WHEN** Human 明确提交匹配当前 Candidate 的意见
- **THEN** 系统 SHALL 原子记录整批意见并执行既有 Rework
- **AND** 相同命令重试 SHALL NOT 重复提交或丢失部分意见
- **AND** 旧绑定 SHALL 回到待复核，原始观察与历史记录 SHALL 保留；材料未变化也不得跳过新复核

#### Scenario: Candidate 变化或草稿未处理

- **WHEN** Human 提交 Rework 时 Candidate 已变化，或 Human 在尚有未提交意见时选择 Accept
- **THEN** Candidate 不匹配的 Rework SHALL 被拒绝并保留草稿，不得静默转移意见或丢弃它们
- **AND** 尚有未提交意见 SHALL NOT 单独拒绝 Accept；Accept SHALL 继续检查当前精确材料与其他真实条件

#### Scenario: Agent 回应返工而不修改承诺

- **WHEN** Agent 处理已提交意见
- **THEN** 新证明 SHALL 逐条说明处理结果及剩余限制
- **AND** 未被评论的要求 SHALL NOT 被视为已验收；新增承诺 SHALL 要求明确 Definition 变更

#### Scenario: 返工入口打开整体意见

- **WHEN** Human 从 Ready 卡片或详情点击返工，包括当前已处于需求与验收页签
- **THEN** SHALL 打开整体返工意见输入弹窗并复用当前精确 Candidate 的逐项及整体草稿；点击本身 SHALL NOT 启动 worker 或改变 Stage
- **AND** Requirement/Evidence 区域 SHALL NOT 提供“不同意此结论”、逐项编辑、补充整体意见或独立保存入口；弹窗 SHALL 统一编辑可选整体意见，并按原 Requirement 编号只读展示已有逐项意见
- **AND** 明确提交后 SHALL 保存同一批意见并调用既有 Rework 执行链；失败 SHALL 可见且保留草稿，关闭或取消 SHALL NOT 提交命令，成功后进入真实执行 Session

#### Scenario: 未填写意见仍可返工

- **WHEN** Human 打开当前 Ready Candidate 的返工弹窗，整体意见与逐项意见均为空或只有空白字符
- **THEN** 意见 SHALL 保持可选，草稿读取成功且没有提交中操作时 SHALL 能够明确提交返工；界面 SHALL NOT 额外要求至少一条非空意见
- **AND** 仅有逐项意见时 SHALL 同样允许整体意见留空，已有草稿保存、Candidate 校验、原子返工与失败重试 SHALL 复用既有链路
- **AND** 空意见 SHALL NOT 被解释为 Human Accept、Requirement 通过或新的承诺；加载未完成、读取失败及 Candidate 不匹配时 SHALL NOT 提交

#### Scenario: 关闭弹窗保留审阅现场

- **WHEN** Human 在返工弹窗编辑整体意见后关闭弹窗、切换 R/E 或收到后台刷新
- **THEN** 当前 Candidate 下尚未提交的文字与已有保存事实 SHALL 保留，再次打开继续同一份草稿；已保存草稿仍可按现有规则重启恢复
- **AND** Candidate 改变时 SHALL NOT 把旧意见自动绑定到新材料

#### Scenario: 有意见时明确接受当前成果

- **WHEN** 当前 Candidate 的逐项或整体意见非空，且 Human 明确点击 Accept
- **THEN** 无论意见仍在编辑还是已保存但未提交 Rework，Board、详情、Host 预检、Accept 命令及 Core 终态接纳 SHALL NOT 仅因意见存在而拒绝
- **AND** 已保存意见 SHALL 在验收后仍按原 Candidate 归属可读；系统 SHALL NOT 自动清空意见、提交 Rework 或把意见解释成未决的 Human blocker
- **AND** Accept 的显式选择、精确依据、执行占用及目标写入安全条件 SHALL 继续生效

#### Scenario: 失败后恢复验收不要求删除意见

- **WHEN** 一次 Accept 失败后仍有已保存审阅意见，Human 按原回执恢复同一次验收
- **THEN** 意见存在 SHALL NOT 成为新的恢复拒绝条件，已保存内容 SHALL 保留
- **AND** 恢复 SHALL 继续遵守原计划身份、适用依据与已完成步骤的保护，不因本条放宽这些条件



## ADDED Requirements

### Requirement: 验收互斥绑定执行生命周期并保持有界

Human 完成所需选择并实际开始一次 Accept 或恢复时，Host SHALL 在本次执行步骤开始前获取 Project 范围的进程内互斥锁，并在整个实际执行期间持有。该互斥 SHALL 复用现有共享目标写入边界，与同一 Host 中其他真实持锁的冲突写入保持互斥；本条不放宽非验收操作的既有围栏。一个执行 owner SHALL 统一负责获取、执行、停止和结束后的释放。UI、Change Stage、持久进度、回执或心跳时间 SHALL NOT 单独或共同推断锁仍被持有。资格读取、查看结果和等待 Human 选择 SHALL NOT 持有该目标写锁；基础变化材料准备 SHALL 保持自身既有资源边界，不跨 Human 等待占锁。

Host 存活期间，每次实际执行 SHALL 在开始前确定有限的总执行时限及有限的停止回收等待时限。总时限 SHALL NOT 因下一步骤、内部重试、界面读取或心跳而无限续期。到期或收到停止请求时，同一 owner SHALL 停止启动后续步骤，收束所属可写子进程并等待实际退出。成功、普通失败、正常停止和 Host 内可处理的执行异常 SHALL 在本次可写执行结束后自动释放进程内锁，不要求 Human 先恢复失败 Change。只取消上层等待或丢弃句柄 SHALL NOT 被表述为已停止。

Host 整体崩溃或被终止时，原进程内锁 SHALL 随进程消失；下次启动 SHALL 使旧执行身份失效，并 SHALL NOT 从未完成回执、失败进度或历史 lease 重建活动锁。尚未完成的验收 SHALL 在原 Change 呈现中断现场及原地恢复入口，等待 Human 明确重试；已持久提交的 Done SHALL 保留。启动、查看或返回页面 SHALL NOT 自动重新执行 Accept 或 Agent。该崩溃恢复模型不提供跨 Host 进程持续互斥、旧子进程自动终止或自动接管保证；锁消失 SHALL NOT 被解释为外部效果已完成、已回滚或没有发生。

原地恢复 SHALL 重新获取本次进程内锁，读取持久步骤和真实 Git、工作区及其他所属后置条件，按原验收依据继续剩余步骤。已确认完成的效果 SHALL 保留且不盲目重放；写入已发生但回执尚未记录时 SHALL 先核对实际结果，再沿原步骤结算。无法确认结果、检查本身失败或继续条件不满足时，系统 SHALL 保留现场及具体诊断，允许 Human 处理后原地重试，不猜测成功或自动覆盖材料。原 Effect 围栏、迟到结果拒绝和精确材料检查 SHALL 保持。失败进度与未开始步骤 SHALL 仅作为所属 Change 的历史及恢复责任，不继续占锁或仅因记录存在阻断其他 Change；真实 dirty、conflict 等条件仍由现有 Git 边界检查。

Human SHALL 能在该次执行的既有进度区域发起“停止本次验收”，由同一 owner 处理，不要求先恢复、返工或操作内部锁。实际执行进入目标写入前的检查及基础变化弹窗内 SHALL 同样保持停止可达；操作占用与是否持有目标写锁 SHALL 分开投影。

#### Scenario: 同项目多个 Ready 只有实际执行占锁

- **WHEN** 同一 Project 有多个 Ready Change，Human 完成所需选择并开始其中一个的实际 Accept 或恢复
- **THEN** 该执行 SHALL 先取得进程内锁并持有至本次执行结束；竞争的另一冲突写入 SHALL 获得指向实际持有者的可读占用结果，不与其并发执行
- **AND** 未执行的 Change SHALL 保持可查看，资格读取与 Human 弹窗等待 SHALL NOT 占锁或延长锁生命周期

#### Scenario: 验收成功或普通失败自动释放

- **WHEN** 持锁的验收成功结束，或某一步失败且所属可写执行已退出
- **THEN** 同一 owner SHALL 自动释放进程内锁并保留真实步骤结果；普通失败 SHALL NOT 要求用户先点击恢复才能释放
- **AND** 未开始步骤、失败记录或清理待办 SHALL NOT 被投影为持续占锁；其他 Change SHALL 可按当前真实条件尝试验收
- **AND** 本 Change SHALL 仅在既有后置条件全部满足后进入 Done，释放锁本身不表示验收完成

#### Scenario: Human 从验收进度停止执行

- **WHEN** Human 在进行中的验收进度中明确点击停止本次验收
- **THEN** 同一 owner SHALL 停止后续步骤，按有界停止回收路径结束实际执行，退出后自动释放；重复停止 SHALL 作用于同一个执行，不创建新计划
- **AND** 该操作 SHALL 保留已完成效果和停止原因，不自动返工、不回滚已集成材料、不推断 Done

#### Scenario: 执行超时停止后释放

- **WHEN** 一次验收达到本次总执行时限且 Host 仍在运行
- **THEN** owner SHALL 停止后续步骤并收束所属执行，在停止回收等待时限内等待实际退出；确认退出后 SHALL 自动释放进程内锁
- **AND** 结果 SHALL 保留超时步骤、适用时限、已完成步骤及可确认的外部效果，界面 SHALL 可读并可沿原计划恢复
- **AND** 仅取消等待或收到迟到结果 SHALL NOT 授权同一 Host 内新的并发写入、自动重试 Accept 或把超时改成成功

#### Scenario: 停止未能确认退出时准确限定影响

- **WHEN** Host 仍在运行且停止回收等待达到上限，但本次可写执行仍未确认退出
- **THEN** Host SHALL 在有限等待后返回具体的停止失败或结果未确认诊断，指明所属 Change、步骤、可用的进程与命令信息及处理入口
- **AND** 原 owner SHALL 在该 Host 生命周期内继续观察和收束，保留可重新读取的原结构化诊断并允许再次请求停止；实际退出前 SHALL NOT 仅凭超时把同一 Host 的写权限交给第二个执行者
- **AND** 限制 SHALL 只作用于冲突写入，项目读取与不冲突的独立工作 SHALL 保持可用；确认退出后 SHALL 自动释放，无需修改数据库或回执

#### Scenario: 已停止失败的 Change 不拖住其他验收

- **WHEN** Change A 的验收已停止并释放进程内锁，保留失败及恢复记录，Human 对 Change B 发起验收
- **THEN** B SHALL 重新读取自身资格与真实目标状态，A 的失败、Prepared 记录或恢复待办本身 SHALL NOT 成为项目占用阻断
- **AND** 若目标留下冲突或未提交内容，B SHALL 展示具体 Git 条件，不伪装成 A 仍持锁，也不自动丢弃材料

#### Scenario: 恢复重新获取锁并保留原进度

- **WHEN** Human 在原 Change 明确恢复失败或中断的验收
- **THEN** 恢复 SHALL 重新获取本次进程内锁并设置有限时限，核对原验收依据、持久步骤和真实后置条件，再继续剩余步骤
- **AND** 已完成步骤 SHALL NOT 盲目重放；期间其他 Change 已推进目标时 SHALL 使用既有基础变化和计划适用性规则，不以旧锁、旧检查或旧 Human 选择授权新材料
- **AND** 恢复成功、普通失败与正常停止 SHALL 遵守同一结束释放规则

#### Scenario: Host 崩溃后锁消失并保留中断现场

- **WHEN** Host 在验收中途整体崩溃或被终止，Human 随后重新启动应用并回到原 Change
- **THEN** 原进程内锁 SHALL 已不存在；旧执行身份 SHALL 失效，历史 lease、未完成回执及进度 SHALL NOT 被恢复成活动锁
- **AND** 尚未完成的验收 SHALL 显示已记录步骤及中断或待恢复信息，并提供原地恢复入口；已持久提交的 Done SHALL 保持
- **AND** 系统 SHALL 等待 Human 明确重试，不自动重新执行 Accept 或 Agent；锁消失不证明旧子进程已退出或未知效果已经完成
- **AND** 旧执行者的迟到结算 SHALL 被既有围栏拒绝，无法确认的外部效果 SHALL 保留原事实并由恢复回读

#### Scenario: 写入完成但回执缺失时原地恢复

- **WHEN** 外部写入已经发生，但 Host 在记录对应步骤完成之前崩溃，Human 明确恢复原 Change
- **THEN** 恢复 SHALL 先读取实际 Git、工作区或所属结果，核对其与原步骤和验收依据一致
- **AND** 能确认已完成时 SHALL 沿原回执结算并继续剩余步骤，不为补写进度而重新执行同一效果
- **AND** 原 Candidate、Human 选择及已提交结果 SHALL 保留，不能因回执缺失推断写入从未发生

#### Scenario: 原地恢复无法确认结果时保留现场

- **WHEN** 恢复读取失败，或观察到的实际材料与原步骤后置条件无法对应、目标仍不满足继续条件
- **THEN** 系统 SHALL 保留中断现场与原进度，展示原错误来源或具体材料差异
- **AND** SHALL NOT 猜测步骤成功、盲目重放或自动覆盖材料；Human 处理后 SHALL 能在同一 Change 原地重试
- **AND** 本次恢复执行收束后 SHALL 释放进程内锁，保留的未确认记录本身不形成持续项目占用

#### Scenario: 项目停止不提前撤销活动写入互斥

- **WHEN** Host 存活期间 Human 请求停止 Project，或应用执行正常退出清理
- **THEN** 这些入口 SHALL 请求活动验收的同一 owner 停止，确认本次可写执行结束后才释放进程内锁
- **AND** 未确认退出 SHALL 保留具体失败或 pending 事实，不通过直接清除历史 lease 或取消上层等待来报告停止完成
- **AND** Host 整体崩溃或被终止 SHALL 使用崩溃后的原地恢复规则，不要求保留跨进程活动锁

#### Scenario: 迟到停止不影响新的恢复执行

- **WHEN** 已结束执行的停止请求迟到，而同一 Change 已开始新的验收或恢复
- **THEN** 停止 SHALL 只作用于原来被观察的那次实际执行，即使命令身份被重用也不得停止新执行
- **AND** 界面重新进入时 SHALL 读取当前 owner 的执行及停止诊断，旧响应不得覆盖新执行

#### Scenario: 停止与最终提交保持确定边界

- **WHEN** 停止请求与验收最终提交同时发生
- **THEN** owner SHALL 在进入最终提交前检查停止；已接纳停止时不得启动新的最终提交
- **AND** 已原子提交的 Done SHALL 保持真实结果，不因迟到停止回滚或改写；停止请求不自行构成 Human Accept
