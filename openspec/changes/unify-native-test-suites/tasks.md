# Tasks

- [x] 盘点框架入口、重复准备与已有复用能力，先建立行为差量。
- [x] 统一常规 Vitest 生命周期、初始化与浏览器驱动 fixture。
- [x] 迁移 96 个 Playwright 套件、2 个独立浏览器脚本和 OpenSpec 检查，删除旧 Playwright 运行入口。
- [x] 删除多选择合并机制及其测试、ToolName 编译夹具、历史策略编译变异和重复 TypeScript 规则测试。
- [x] 收敛 Catalog，保留 Host/OpenSpec/真实 Agent 的材料与能力边界。
- [x] 更新 Scenario coverage，执行类型、Schema、OpenSpec 和定向实现验证；完整结果与失败见 verification.md。
- [x] 用户明确确认后，删除其余 Rust Host 人工编译夹具、专属 Vitest project、测试接线及原生历史现场重试分支；保留真实 Host Clippy 步骤。
- [x] 收口现有原生命令与浏览器套件失败；不扩张为未经授权的产品修复。
- [x] 全量审阅现有用例，删除元测试、代码形状断言、已替换展示契约、旧入口及无消费者夹具；保留当前功能和通用迁移行为，删除开发期特定版本专用测试，记录失去的验证范围。
- [x] 按成熟框架组织测试并撤回按发现身份推算的比例，见 verification.md。
- 原比例任务按用户最新要求撤回；不再计算比例，改为逐项处理所有可由框架接管的装配，见 [执行结构整改计划](execution-structure-plan.md)。
- [x] 消除业务与正式构建反向引用 quality，验证 quality 不可用时业务仍可编译。
- [x] 清理公开测试库旧切片、重复运行与重复外部准备，并完成独立 CR。
- 后续外部边界：真实 Agent 停止后恢复由用户暂停的工作在本次组织收口后重跑；本轮未代跑。
- [x] 审查最终 staged diff 并独立 commit；暂停工作的 stash 保持未恢复，并行 v54 业务修复按补丁隔离。

- [x] 按最新边界扫描全部现有测试：审查被测对象和断言语义，删除元测试、实现形状断言与施工轮次标记；迁移测试由独立工作处理。
- [x] 使用原生 repeats/bail、nextest stress/fail-fast 和官方报告替换重复执行与调度机制，删除旧资源调度和结果复用。
- [x] 保留暂缓测试并确认 fast/full 排除；将 coverage 缺口与已选用例成败分离。
- [x] 验证修改的既有功能用例、原生执行接线、初始化及清理，完成独立 CR；按本次差量提交，实际范围与发现限制见 verification.md。

- [x] 清除剩余手写 Hook state/ref/effect/订阅执行器，包括暂缓套件；直接复用 React、Vitest、Tauri mockIPC 和现有 Workspace Provider。
- [x] 清理迁移中确认的旧恢复预期及一个重复输入用例；保持产品代码和 migration 边界不变。
- [x] 只执行受影响的 23 个套件，274 个不同用例通过；复跑 CR 修正处，完成独立复核并按本任务提交。

- [x] 按八项原则复核现有套件，删除已退役接口、元断言、实现形状和已被 owner 直接证明的重复组合；保留独有补页阅读锚点。
- [x] 将普通组件迁入既有 Browser Mode，使用成熟 React render/cleanup，删除逐文件服务器与 BrowserCommand 执行层。
- [x] 按消息队列操作与发送接纳责任拆分达到门禁的测试文件；保留真实整页/原生驱动边界。
- [x] 完成最终定向执行、类型/OpenSpec/Scenario 关联验证及独立八项 CR，并提交本次差量。

- [x] 继续迁移五个普通组件套件至 Browser Mode，共享应用及当前页面的静态服务交给 Vite；删除替换后的 HTTP/MIME 路由和未使用的事件构建插件。
- [x] 拆小 Board、横向列表、Composer 和 blocker 的组合用例，移除旧展示预期与重复断言，保持既有功能边界。
- [x] 经用户授权先补弹窗 delta，再最小修复 StorageMaintenance 原生模态层级；现有项目打开场景定向通过，迁移实现不变。
- [x] 完成受影响用例、类型、OpenSpec 和 Catalog/Scenario 关联验证；实际命令与暂缓项见 verification.md。
- [x] 完成最终差量独立 CR 与八项复核，审查 staged diff 后以单一 commit 收束。

## 页面准备与短场景收束

- [x] 以原生 project 分离完整 App 准备，减少 preflight 重复构建，并保持暂缓排除。
- [x] 删除旧尺寸脚本，替换准备页手写静态服务器和普通组件 root 装配。
- [x] 拆小 Rail 与 Appearance，保留当前功能证据，删除私有形状断言。
- [x] 完成受影响功能、类型、OpenSpec、Catalog/coverage 和原生发现定向验证。
- [x] 完成最终独立 CR、八项复核并提交。

## 执行结构整改（当前推进顺序）

此前勾选项记录各批当时的范围，不代表当前全量清零。当前验收以 [分阶段计划](execution-structure-plan.md) 的清单、阶段 CR 和实际结果为准。

- [x] 阶段 1：明确结构、职责和验收契约，独立 CR 通过；旧 design 比例要求已同步撤回。
- [x] 阶段 2：完整入口与文件归位清单，独立 CR 通过；枚举遗漏与保护冲突已修正。
- [ ] 阶段 3：公共装配迁入框架生命周期，定向验证及独立 CR。
- [ ] 阶段 4：所有功能装配链按批迁移，逐批验证及独立 CR。
- [ ] 阶段 5：逐槽位复扫并裁定所有剩余命中，独立 CR。
- [ ] 阶段 6：核对实际选择与最终证据，独立 CR、提交收束。
