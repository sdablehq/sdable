## Why

专项目前分别负责批量创建 Draft 和逐个交付方案，拆开了单 Plan 的完整创建操作。点击「创建专项」也缺少单 Plan 已有的进度弹窗。

本次交付两个结果：每个成员的 Draft 与完整 Definition 由同一次 Plan 创建操作贯穿；用户从专项进度弹窗可以跟踪这些操作直到专项建立关联。

## What Changes

- 修改 `initiative/confirmation` 的「专项按确切确认一次交付」，按准备基线、创建成员、建立关联交付新专项。
- 在 `user-interface/initiative-review` 增加专项创建进度。原会话入口的完成判据直接消费最后一步的成功回执。
- 范围为新建专项。已有专项修订、历史记录以及成员 Change 的启动顺序沿用现行行为。