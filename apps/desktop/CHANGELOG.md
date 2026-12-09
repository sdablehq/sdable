# App changelog

## [0.2.0](https://github.com/sdablehq/sdable/compare/v0.1.0...v0.2.0) (2026-12-09)


### ⚠ BREAKING CHANGES

* **release:** release:mark、release:pr、release:impact 命令入口与逐变更发布意图文件已删除；产品候选改由 GitHub Release PR 维护。
* **openspec:** 准备态 Current Spec 的材料目录提供引用、版本和来源。尚未加载正文的目录项省略 characters，调用方通过 read_context 或 read_context_batch 精确读取正文和字符数。已载入同文正文的合并条目仍可提供字符数。
* **plan:** 外部工作流省略 apply 时，全部声明的产物默认必需， 包括此前可省略的通配产物。每个必需产物须提交匹配文件，带首尾空白 的产物声明会阻止工具发布。创建和编辑使用精确材料路径、Context 和 Capability 标识。修订允许只改标题或说明，提供 documents 时须提交 完整材料。v4 仅预留而未登记版本的请求在升级后返回 plan-request-unverifiable，须用新请求身份重提。
* **orchestration:** Project 数据库升至 v4。托管响应在顶层提供 paused，持久配置移除 paused 与 pauseReason。

### Features

* **agent-connection:** probe built-in sources on first settings visit ([fac588d](https://github.com/sdablehq/sdable/commit/fac588d4003483c5b84ae6311a179b84e075f972))
* **agent-runtime:** deliver Sdable context per provider ([589cca1](https://github.com/sdablehq/sdable/commit/589cca1779e48dd2feb1e1311ea920865f6d968a))
* **change-definition:** bind plan versions to project workflows ([977cab1](https://github.com/sdablehq/sdable/commit/977cab14ae17465823fa0c598f7b4daf02a01a37))
* **change-definition:** compose predecessor Spec baselines in isolation ([79787e8](https://github.com/sdablehq/sdable/commit/79787e82b47e153eac7ecfc84df6a741b51bbcb2))
* **change-definition:** create Contexts and capabilities in one plan ([8b45647](https://github.com/sdablehq/sdable/commit/8b456472abeba6e06b0dd7900782329a7f3e205d))
* **change-definition:** deliver external workflow plan files ([1ff3428](https://github.com/sdablehq/sdable/commit/1ff3428d28922d2e7dbf8f11e9c77f6bb77aae39))
* **cursor:** discover models and tiers through ACP session config ([b13398c](https://github.com/sdablehq/sdable/commit/b13398cf5ba5a0e92bf986923ea43c379de1fa4d))
* **cursor:** load models and tiers on demand and release connections ([4e6b7c4](https://github.com/sdablehq/sdable/commit/4e6b7c4c761229b3e93b720c2a97010d28c55f55))
* **desktop:** deliver a managed Git runtime with the app ([73cc9f5](https://github.com/sdablehq/sdable/commit/73cc9f532cd739751cfc1e3eeb0ed405c772daec))
* **desktop:** run Host Git from the managed application runtime ([263bdc3](https://github.com/sdablehq/sdable/commit/263bdc3f2666a48b619e2f6bbf8ec39bbf7b3bbf))
* **initiative-plan:** complete session submission and versioned review ([9075f42](https://github.com/sdablehq/sdable/commit/9075f423db48554c97042ec9ff8bd175994d7728))
* **initiative-plan:** declare draft goals and member dependency graphs ([fbbb3eb](https://github.com/sdablehq/sdable/commit/fbbb3ebbc5d1cdcf7203c9cb54842f612e38a01a))
* **initiative:** confirm member graphs and persist whole-graph checks ([c1c1201](https://github.com/sdablehq/sdable/commit/c1c12017f56f4447203d3323c331975cb7ff74d0))
* **initiative:** 从看板查看并编辑专项依赖 ([1555be2](https://github.com/sdablehq/sdable/commit/1555be29daceb4e6688b0135dc08c225c4781753))
* **initiative:** 按生效依赖调度成员并提供施工上下文 ([ab028e4](https://github.com/sdablehq/sdable/commit/ab028e4571601c27ade429715c2bb1df802e2061))
* **initiative:** 统一专项画布、准备复选框与 Board 成员拖放 ([2749a0e](https://github.com/sdablehq/sdable/commit/2749a0efe7467d347d081666cbccd73e2883b37b))
* **initiative:** 统一会话专项入口与审阅弹窗 ([1779bda](https://github.com/sdablehq/sdable/commit/1779bda1677ba476d7193afa450c5d8ab4ef9465))
* **plan:** 统一 OpenSpec 工作流材料契约 ([3e329ca](https://github.com/sdablehq/sdable/commit/3e329ca45ec5193512dea61024f747c60e268e9b))
* **release:** 按产品维护唯一 GitHub 发布候选 ([c50d575](https://github.com/sdablehq/sdable/commit/c50d575b3a9932576b8a3974ea51d3b0905dc7bd))


### Bug Fixes

* **authority:** 按创建命令分配 Draft 并移除内容去重 ([8c4791c](https://github.com/sdablehq/sdable/commit/8c4791c1a7f7b2aa99dd05b89ee8239280ee6d0e))
* **desktop:** restore Safari 16.4 notification compatibility ([5df2bc2](https://github.com/sdablehq/sdable/commit/5df2bc2ab12ffa9e6f878ecd0200e06ecdb17a56))
* **initiative:** 删除 Change 时解除活动专项归属 ([8c01626](https://github.com/sdablehq/sdable/commit/8c01626f32d82dce7fca0b7d6c643b0e2b7d5980))
* **initiative:** 整组确认逐份保存成员 Definition 并恢复中断交付 ([9b038fd](https://github.com/sdablehq/sdable/commit/9b038fd92f09fd0738b3363f2c85a3bf6b486446))
* **openspec:** 按 Change 固定的 Schema 发布和验证修订材料 ([c9dd99d](https://github.com/sdablehq/sdable/commit/c9dd99d3a1dc15ca353aa51f5e19bd8e4ddd2e3f))
* **openspec:** 按用途拆分 Current Spec 读取 ([55d4ed0](https://github.com/sdablehq/sdable/commit/55d4ed0f1fbaf8fefd273774ac6edf556cf699d7))
* **orchestration:** 由项目激活实例管理托管开关 ([010ea58](https://github.com/sdablehq/sdable/commit/010ea585853c19abed8c0127aefb939c69cb49c0))
* **storage:** migrate published Project layouts before activation ([7736c26](https://github.com/sdablehq/sdable/commit/7736c2689ceed65f79a3104ee510b65f309422cd))

## 0.1.0

- 首个源码预览版本。
