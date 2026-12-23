# initiative/membership Specification

## Purpose

TBD - created by archiving change 3-aeb2f5c517ca. Update Purpose after archive.

## Requirements

### Requirement: 专项拥有项目内当前成员依赖图

专项 SHALL 按稳定身份读写标题、目标和当前成员图。每个 Change 至多属于一个活动专项。Delete 将活动成员置为 Cancelled 时，SHALL 在同一项目事务中按现有成员移除规则解除其活动归属。

#### Scenario: 编辑成员与图

- **WHEN** 用户增删成员、调整直接前序或更名
- **THEN** 提交完整有效修改；缺失端点、循环或写入冲突返回具体依据。移出成员保留 Change 原阶段，并按剩余成员结算专项状态。

#### Scenario: 并发纳入

- **WHEN** 两个活动专项同时纳入同一 Change
- **THEN** 一个操作成功，另一操作返回现有专项；释放活动归属后可重新纳入。

#### Scenario: 删除活动专项成员

- **WHEN** Delete 最终提交活动专项成员的 Cancelled 状态
- **THEN** 当前成员图及活动归属查询与从同一成员图手动移除该成员的结果一致，保留既有专项历史版本。

#### Scenario: 解绑写入失败后重试

- **WHEN** Delete 最终事务中的解绑写入失败
- **THEN** 回滚本次 Cancelled 与专项关系变更，沿原删除请求重试；成功后重复结算得到原结果。

### Requirement: 专项按当前成员汇总准备状态

Initiative SHALL 按当前成员计算 `all(ready)`。Draft 读取自身准备标记，Running、Ready 和 Done 计为 `true`，已解绑的 Cancelled 退出集合。整项勾选或反选时，批量设置所有可编辑 Draft 的准备标记。单个 Draft 的准备标记只由对该成员的编辑或整项批量操作改变。

#### Scenario: 整项勾选、单独反选与整项反选

- **WHEN** Human 勾选含有多个可编辑 Draft 的专项，随后单独反选其中一个 Draft
- **THEN** 整项勾选设置全部可编辑 Draft 的标记。单独反选仅清除该成员的标记，专项汇总随即为未就绪，其余成员保留各自的标记。随后反选整个专项会清除全部可编辑 Draft 的标记。

#### Scenario: Ready 成员与空专项
- **WHEN** 专项含一个 Ready 和一个已勾选的 Draft，或最后一个成员已解绑
- **THEN** 前者汇总就绪；空专项不自动入队。

### Requirement: 专项取得推进机会后按生效成员图选择可启动成员

Initiative SHALL 在获得托管推进机会后按生效图选择成员。实际启动时专项复核整体仍就绪、候选自身的首次启动资格、当前直接前序全部 Done，以及候选方案对实际目标提交的适用性。候选需要修订时仅挂起该分支，其他可启动成员仍可使用可用名额。整图 Check 的状态不参与启动准入。

#### Scenario: 从只勾选 B 到专项就绪后启动 B

- **WHEN** 已开启项目托管，活动专项只有 A、B、C，A 已 Done，B、C 均为直接依赖 A 的 Draft。Human 只勾选 B，C 尚未勾选
- **THEN** 专项的 `ready` 为 `false`，即使有空余名额，托管也不向专项分配推进机会，B 不单独启动。
- **WHEN** Human 再勾选 C，项目授权有效且有可用名额，B 具备启动资格且方案适用，C 的方案对实际目标提交复核失败
- **THEN** 专项的 `ready` 为 `true`，托管向专项分配机会。专项按生效图确认直接前序 A 已 Done，仅挂起 C 分支，选择 B 启动。整图 Check 缺失、进行中或失败均不触发或阻塞这次启动，托管对 B 的同一次执行只结算一次。

#### Scenario: 汇合成员按当时生效的直接前序准入

- **WHEN** 就绪专项中的 D 直接依赖 B、C，B 已 Done，C 尚未 Done
- **THEN** D 保留原阶段和准备标记，等待 C 且不占启动名额。C 完成后按当前直接前序及其实际合入结果复核 D，无须回查间接祖先。若有成员取消，后续准入读取当时生效的图，已解绑成员及已移除的边不再参与判断。

### Requirement: 正式专项按当前成员完成

正式专项 SHALL 保存唯一的 status，取值为 Active、Done、Abandoned。新建初始化为 Active，主动放弃转为 Abandoned。成员 Change 进入 Done 或当前成员集合生效时，专项 SHALL 在同一事务内按提交后的成员集合判断：Active 且至少有一个成员且当前成员全部 Done 时转为 Done。终态专项保留稳定身份、历史成员图及版本，专项详情可回读其状态。

#### Scenario: 最后一个成员完成或成员集合生效
- **WHEN** 最后一个未完成成员进入 Done，或创建、修订、纳入、移出、Delete 解绑使生效图只含 Done 成员
- **THEN** 同次提交专项 Done。尚有未完成成员或成员为空时专项保持 Active。提交失败回滚本次业务变更，沿原操作重试得到一次结果。

#### Scenario: 旧项目首次升级
- **WHEN** 项目从仅记录 abandoned 的版本升级
- **THEN** 已放弃专项为 Abandoned，其余按当前成员集合应用同一完成条件。第一次打开即可读到正确状态和原历史，重开结果一致。
