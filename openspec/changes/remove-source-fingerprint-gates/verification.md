# 本次实现与验证记录

日期：2026-10-01。基线：`33a78749a99efda2fdc8c3d4cf701ba2a937c021`。本次在隔离的 `codex/simplify-checks` 分支完成，未改用户数据、历史回执或发布兼容性 lock。

## 实现范围

- Core、Host、Bundle 停止生成和比较迁移源码指纹。新建记录的现有 audit checksum 字段为空；旧回执保持原值。步骤身份、owner、来源/目标和顺序，以及实际数据、备份、候选与恢复校验保留。
- Rust/Node Managed JSON 删除重复 digest，继续使用随机 revision、写入锁、完整解码/领域校验、原子发布和不确定提交恢复。
- 删除 immutable source 清单、writer 表达式 scanner/登记表、样式/文案/工作区源码扫描 gate，以及 Tilt inventory 的硬编码摘要。真实下载产物和 notice 内容完整性检查保留。
- 删除 design.md 列出的 18 个纯源码断言或空壳测试文件，另删除退役 writer scanner 的测试；混合文件保留实际函数调用、渲染和协议断言。10 个混合文件由 81 个 test 调用减到 32 个，另收束 control-plane 和 change-action-parity 的源码断言。
- Catalog 由 50 个 Definition 减到 39 个，Cargo 调用由 49 次减到 12 次，前端完整构建由 2 次减到 1 次。完整 Core/Host、既有 Node/Python 命令和独立 Preview integration crate 汇入现有 core Definition；选择这些区域现在会运行较粗的本地套件，fast 也包含完整 Host。独立 native/live 前置条件、准备命令及 ignored 测试入口保留。

## 实际执行

日志保存在本工作树 `.test-results/simplification/`，属于本地验证证据，不提交测试输出或构建产物。Cargo 使用既有构建缓存；表中命令省略仅决定输出目录的 `CARGO_TARGET_DIR`。Node 使用已存在的 `SDABLE_BUNDLE_WRITER_LOCK` helper，Bundle 测试另设置同一 `SDABLE_TEST_BUNDLE_WRITER_LOCK`。

| 命令或范围 | 结果 | 日志 |
|---|---|---|
| `cargo test --locked -p sdable-core` | 663 个 library 测试和 1 个 binary 测试通过；2 个既有 ignored，0 失败 | core-final.log |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features -- --test-threads=1` | 668 通过，1 失败，44 个既有 ignored；失败在原始基线复现 | host-confirmed.log |
| `node --test quality/cases/runtime/service-bundle/*.test.mjs quality/cases/scripts/storage-distribution.test.mjs` | 43 通过，3 个 native fixture 测试失败；三者均在原始基线复现 | bundle-final.log |
| 10 个已改混合 contract 文件的 Node 测试 | 31 通过，1 个文件在加载生产模块时失败；原始基线同样失败 | mixed-contracts.log |
| storage-compatibility、tilt-notices、quality-boundary 的 Node 测试 | 13/13 通过 | engineering-gates.log |
| Catalog、control-plane、Done 实际渲染、quality-boundary 与实际 bundle chunks 检查 | 16 个 Node 测试通过，artifact 检查通过；最终修改绑定后另重跑 Catalog 7/7 通过 | catalog-build-contracts.log、catalog-final.log |
| `node scripts/build-app-runtime.mjs`；`node_modules/.bin/tsc -b`；`node scripts/build-frontend.mjs` | 三条 package build 中声明的命令依次通过 | build-declared-steps.log |
| `cargo build --locked -p sdable-desktop --bin sdable-desktop` | 通过 | host-manifest-build.log |
| `node scripts/check-storage-compatibility.mjs --executable <新构建的 sdable-desktop>` | 通过，19 formats | storage-manifest.log |
| OpenSpec strict、source-size、quality-boundary、Rust 2024 格式与 `git diff --check` | 通过；仅检查/格式化本次修改的 Rust 文件 | openspec-final.log、source-size.log、quality-boundary-final.log、rustfmt-final.log |
| Catalog `validateDefinitions` 与 Current Scenario 投影 | 0 diagnostics；缺失覆盖如实投影 | scenario-coverage.json |

混合文件命令为：

```sh
node --test \
  quality/cases/contracts/agent-connection-entry.test.ts \
  quality/cases/contracts/agent-model-discovery.test.ts \
  quality/cases/contracts/agent-turn-failure.test.ts \
  quality/cases/contracts/change-deletion-progress.test.ts \
  quality/cases/contracts/change-detail-presentation.test.ts \
  quality/cases/contracts/change-operation-isolation.test.ts \
  quality/cases/contracts/change-service-selection.test.ts \
  quality/cases/contracts/product-copy-policy.test.ts \
  quality/cases/contracts/service-runtime.test.ts \
  quality/cases/contracts/setup-guide.test.ts
```

首次 `pnpm build` 在 pnpm 自动依赖检查尝试重装时以 `ERR_PNPM_ABORTED_REMOVE_MODULES_DIR_NO_TTY` 退出，未执行构建管线。未重装或删除共享 node_modules；随后直接执行 package 声明的三条构建命令。因此这里只证明已存在依赖上的类型和产物构建，不声称 pnpm 安装入口通过。runtime notice 收集另报告 1 个 missing text 和 Swift dependency checkouts 未 staged；未执行公开发布门禁，未将其修成通过。

首次格式检查误用 edition 2021；核对两个 Cargo.toml 的实际 edition 2024 后更正检查，并只整理本次删除 import 产生的一处行折叠。该过程未改行为。

## 保留的失败与范围边界

这些失败没有被跳过、修改断言或隐藏。它们不阻止本次变更对应的成功、冲突、失败和恢复测试执行，但完整套件不是全绿；按任务边界记录，未展开根因调查或相邻修复。

| 位置与现象 | 原始基线证据 | 本次影响 |
|---|---|---|
| Host `storage_maintenance::tests::malformed_application_json_keeps_parse_cause_through_maintenance_refusal` 断言 diagnostic sources 至少 2 个失败 | host-diagnostic-baseline-forced.log：从原始 Git archive 强制重编译后，相同测试/断言失败 | 不涉及本次删除的指纹判断；错误路径与该断言未修改 |
| Bundle `native.test.mjs` 的 durable identity、setup failure、start failure 三例收到无预期文本的通用 Error | native-baseline.log：原始文件及 runtime 三例全部同样失败 | 未修改 native 执行与这些断言；相关 publication/managed JSON/storage format/maintenance 测试通过 |
| `agent-model-discovery.test.ts` 加载 `agentConnection.ts` 时找不到扩展名省略的 `src/lib/errorReporting` 模块 | agent-model-baseline.log：原始测试和生产模块同样 ERR_MODULE_NOT_FOUND | 保留真实 canOpenAgentInput 测试，但本环境未执行到其断言 |

上述三个失败类别的根本原因尚未确认。原始 checksum 回归还保留于 baseline-fingerprint.log：只改错误接口源码会改变 Session 16→17 checksum；现在对应正常读取、旧审计续做、恢复和稳定步骤拒绝测试均通过。

完整合并后的 Catalog 运行没有整体重跑；本轮执行的是表中列明的受影响套件与工程检查。未重跑独立 Preview integration crate、全部浏览器、真实 Provider、已安装原生 App 或发布矩阵。Host MCP 生产 transport 的 fixture 测试属于源码执行证据，不能替代真实 Agent/Provider 验收。

`about-settings`、`chat-governance`、`change-deletion`、`settings-startup` 等仍有未在本轮清理的源码断言；其他历史宽泛绑定也未完成全库审计。它们仅为后续候选记录，不宣称已完成所有测试精简。

## Scenario 覆盖对照

Current 共 1548 个 Scenario。唯一绑定地址由 1548 减到 1515；缺失可执行绑定从 3 增至 36，其中本次新暴露 33 个，列在下表。已有 helper 或渲染测试只提供其实际观察范围内的证据；保留组绑定不代表每个 Scenario 均得到独立、完整、已通过的证明。

| Capability | Requirement | 新增无绑定的 Scenario |
|---|---|---|
| application-settings | Preview Settings 使用统一入口并保持局部权威 | Bundle 卡片说明 Node Runtime 归属 |
| application-settings | Preview Settings 使用统一入口并保持局部权威 | Human 删除已创建 Service |
| application-settings | Preview Settings 使用统一入口并保持局部权威 | Human 打开 Preview Settings |
| application-settings | Preview Settings 使用统一入口并保持局部权威 | Settings 投影 Bundle 生命周期动作 |
| application-settings | Preview Settings 使用统一入口并保持局部权威 | 一个 Preview 配置区域操作失败 |
| application-visual-system | 宿主界面由全局视觉基础值拥有重复样式 | Human 在宿主界面之间切换 |
| application-visual-system | 宿主界面由全局视觉基础值拥有重复样式 | 开发者新增宿主样式 |
| application-visual-system | 应用使用单一语义字号层级 | Human 使用外观偏好调整字体 |
| application-visual-system | 应用使用单一语义字号层级 | Human 浏览 Settings 全部内容 |
| application-visual-system | 应用使用单一语义字号层级 | Human 浏览不同应用 Surface |
| application-visual-system | 应用使用单一语义字号层级 | 开发者新增文字样式 |
| application-visual-system | 应用使用单一语义字号层级 | 旧标题尺寸入口不可达 |
| application-visual-system | 扁平化层级通过语义表面与有限投影表达 | Human 使用不同交互状态 |
| application-visual-system | 扁平化层级通过语义表面与有限投影表达 | Human 切换主题和阅读密度 |
| application-visual-system | 扁平化层级通过语义表面与有限投影表达 | Human 打开覆盖层 |
| application-visual-system | 扁平化层级通过语义表面与有限投影表达 | Human 查看附属上下文与临时浮层 |
| application-visual-system | 扁平化层级通过语义表面与有限投影表达 | Human 阅读主表面与独立内容单元 |
| application-visual-system | 操作按对象作用域与容器建立一致的视觉焦点 | Human 在确认弹窗作出决定 |
| application-visual-system | 操作按对象作用域与容器建立一致的视觉焦点 | Human 查看只读或进度弹窗 |
| application-visual-system | 操作按对象作用域与容器建立一致的视觉焦点 | Human 编辑表单或查看对象 |
| application-visual-system | 组件类型各自统一几何与密度 | Human 浏览控件、卡片与弹窗 |
| behavior-catalog | Current Specs 投影保留权威文件层级 | Spec 文件内容在两次检查之间变化 |
| behavior-catalog | Current Specs 投影保留权威文件层级 | 检查包含多个 Requirement 和 Scenario 的 Spec |
| behavior-catalog | Specs 以稳定层级展示并通过 Change 修改 | Human 提议修改一个 Spec |
| behavior-catalog | Specs 以稳定层级展示并通过 Change 修改 | Human 逐层查看行为 |
| behavior-catalog | Specs 以稳定层级展示并通过 Change 修改 | Human 首次打开 Specs |
| behavior-catalog | Specs 以稳定层级展示并通过 Change 修改 | Scenario 容器沿用 Requirement 正文底色 |
| behavior-catalog | Specs 以稳定层级展示并通过 Change 修改 | Specs 展开层级保留既有展示与递进对齐 |
| principle-management | Principle 卡片分离 application 与 scope 操作 | Human 将 Base Principle 切换为 Optional |
| principle-management | Principle 卡片分离 application 与 scope 操作 | Human 将 Optional Principle 切换为 Base |
| principle-management | Principle 卡片分离 application 与 scope 操作 | Human 移动 Principle scope |
| principle-management | Principle 卡片分离 application 与 scope 操作 | Principle 正在保存 |
| project-management | 应用以本地 Project 为入口且不要求 App 账号 | Human 打开本地应用 |

本次三个 delta 仍位于 active Change，Current 未推广，Change 未归档。Git commit 仅收束本次工程修改，不生成 SDable Run、Ready、Definition 确认、Human Accept 或发布事实。
