## Why

项目托管逐个挑选 Change，会让已勾选的成员在专项尚未整体就绪时提前开工。Human 需要能准备整个专项，并让已经满足依赖的分支独立推进。

## What Changes

活动专项以 Initiative 为编排单位。change-lifecycle/orchestration 观察专项就绪结果，分配项目授权和容量允许的推进机会，并按原操作结算。initiative/membership 汇总成员准备状态，按生效图选择并复核本次可启动的成员。agent-collaboration/session-identity 为该成员的施工 Turn 提供专项目标和直接前序的有界交付摘要。

沿用专项 3 的生效成员图、确认与放弃事实，按原交付顺序在专项 5 的看板和画布之后验收。专项成员托管开放时同步启用本准入。成员取消后的自动解绑由后续 Change 跟进。