## MODIFIED Requirements

### Requirement: 专项按当前成员汇总准备状态

Initiative SHALL 按当前成员计算 `all(ready)`。Draft 读取自身准备标记，Running、Ready 和 Done 计为 `true`，已解绑的 Cancelled 退出集合。整项勾选或反选时，批量设置所有可编辑 Draft 的准备标记。单个 Draft 的准备标记只由对该成员的编辑或整项批量操作改变。

#### Scenario: 整项勾选、单独反选与整项反选

- **WHEN** Human 勾选含有多个可编辑 Draft 的专项，随后单独反选其中一个 Draft
- **THEN** 整项勾选设置全部可编辑 Draft 的标记。单独反选仅清除该成员的标记，专项汇总随即为未就绪，其余成员保留各自的标记。随后反选整个专项会清除全部可编辑 Draft 的标记。

#### Scenario: Ready 成员与空专项
- **WHEN** 专项含一个 Ready 和一个已勾选的 Draft，或最后一个成员已解绑
- **THEN** 前者汇总就绪；空专项不自动入队。
