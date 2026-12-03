# 阶段 3：公共装配归位

状态：实现已迁移，静态独立 CR 未发现新增阻塞；用户明确“暂不运行”本轮定向验证，阶段未完成，代码尚未提交。基线 b94deed40 加上一轮保留的工作树差量。

## 实现范围

- 31 个现有模块归入 setup、browser、tauri、native、data；没有新增执行器、资源池、包装 API 或断言。
- 更新 228 个目的文件/消费者（含移动后的模块本身）的路径引用；删除无消费者的 application-configuration.ts。业务用例内部行为与已登记的待清理项留到阶段 4。
- 全局初始化依旧由 Vitest globalSetup/setupFiles 执行，页面仍使用既有 test.extend；本阶段只改变归属和接线，不宣称原装配已全部清零。
- setup 的类型检查归入 tsconfig.tests，并从 tsconfig.node 的扫描中排除，沿用原 fixtures 所属类型边界；产品类型检查不新增 quality 依赖。
- 原生 fixture 仅移动及修正入口路径；未执行真实 Agent、原生 UI、Rust 编译。数据迁移、历史生产者和有迁移消费者的 assertions.ts 原位不动。

## 迁移映射

| 原位置 | 新位置 |
| --- | --- |
| quality/cases/preview/fixtures/builtAppServer.ts | quality/setup/built-app.ts |
| quality/fixtures/browser-component.ts | quality/fixtures/browser/browser-component.ts |
| quality/fixtures/browser-ipc.ts | quality/fixtures/tauri/browser-ipc.ts |
| quality/fixtures/browser-material.ts | quality/setup/browser-material.ts |
| quality/fixtures/browser-selectors.ts | quality/setup/browser-selectors.ts |
| quality/fixtures/cua-driver-source.ts | quality/fixtures/native/cua-driver-source.ts |
| quality/fixtures/evidence-review-native-fixture.ts | quality/fixtures/native/evidence-review-native-fixture.ts |
| quality/fixtures/evidence-review-native-producer.rs | quality/fixtures/native/evidence-review-native-producer.rs |
| quality/fixtures/fake-cua-sdk.ts | quality/fixtures/native/fake-cua-sdk.ts |
| quality/fixtures/fake-tauri-webdriver.ts | quality/fixtures/native/fake-tauri-webdriver.ts |
| quality/fixtures/human-decisions.ts | quality/fixtures/data/human-decisions.ts |
| quality/fixtures/mcp-attribution-wire.ts | quality/fixtures/native/mcp-attribution-wire.ts |
| quality/fixtures/native-directory-picker.swift | quality/fixtures/native/native-directory-picker.swift |
| quality/fixtures/openspec-material.ts | quality/setup/openspec-material.ts |
| quality/fixtures/project-projection.ts | quality/fixtures/data/project-projection.ts |
| quality/fixtures/reasoning-completion.ts | quality/fixtures/native/reasoning-completion.ts |
| quality/fixtures/release-packaging.ts | quality/fixtures/native/release-packaging.ts |
| quality/fixtures/repository-root.ts | quality/setup/repository-root.ts |
| quality/fixtures/resource-host.ts | quality/fixtures/native/resource-host.ts |
| quality/fixtures/resource-owner.ts | quality/fixtures/native/resource-owner.ts |
| quality/fixtures/scenario-page-ipc-entry.ts | quality/fixtures/tauri/scenario-page-ipc-entry.ts |
| quality/fixtures/scenario-page-ipc.ts | quality/fixtures/tauri/scenario-page-ipc.ts |
| quality/fixtures/session-realtime-host.ts | quality/fixtures/tauri/session-realtime-host.ts |
| quality/fixtures/session-realtime.ts | quality/fixtures/data/session-realtime.ts |
| quality/fixtures/session-structure-work.ts | quality/fixtures/data/session-structure-work.ts |
| quality/fixtures/stage-cua-fixture.ts | quality/fixtures/native/stage-cua-fixture.ts |
| quality/fixtures/tilt-upstream.ts | quality/fixtures/native/tilt-upstream.ts |
| quality/fixtures/ui-app-setup.ts | quality/setup/ui-app-setup.ts |
| quality/fixtures/ui-setup.ts | quality/setup/ui-setup.ts |
| quality/fixtures/ui-test.ts | quality/fixtures/browser/ui-test.ts |
| quality/fixtures/window-geometry.ts | quality/fixtures/tauri/window-geometry.ts |

## 验证证据

- 31 个原文件路径已移除，目标存在；运行源码中的旧完整路径无残留（历史盘点文档不属于运行入口）。
- 移动模块的相对 import 静态解析无新增缺失；git diff --check 通过。
- 对 222 个 TS/TSX 文件仅做语法解析，比较迁移前后诊断，无新增语法错误。使用已安装 TypeScript 4.9.5 parser，JSON import attributes 只在内存中替成它支持的 import assertion；未执行转译、编译、类型检查或测试。
- 本地 stage3-before.json 保存本阶段施工前内容；stage3-only.diff 仅比较本阶段改动。17 个消费者与上轮未验证修改重叠，本阶段只改引用，尚未暂存或提交，不能将上轮差量混入。

## 待批准的定向验证

先完成静态独立 CR，再按确定范围串行运行 quality 的 Node/Tests 类型检查、Node fixture 消费者、两个 Browser Mode project 的代表消费者、页面和成品 App 初始化消费者。完整命令与耗时在报批时列明；不执行 full、Rust 编译、真实 Agent 或隔离验证。

独立 CR 已结束，未发现本阶段新增阻塞。审查者独立核对 228 个目标文件、31 个旧路径移除和 264 处等价路径重定位；动态 URL、esbuild entry、Swift 调用、Rust→Node、临时 Cargo manifest 与 WebDriver 材料复制未发现断链。保护文件未触及，独立 diff 检查通过。该结论仅允许进入获批后的定向验证，不代表阶段最终通过。

用户已明确暂不运行所报类型检查和七个代表消费者文件（Node 三个、Browser Mode 两个、页面一个、App 一个）。没有启动这些命令，也没有扩大到审查者建议的其他消费者。用户随后明确允许在验证暂缓时继续代码整改，阶段 4 据此推进；最终运行验收仍待批准。代码未暂存或提交；阶段 1/2 文档提交不包含本阶段代码。

尚未运行：类型检查、Vitest 定向验证、真实 App 构建，以及始终未申请的 Rust/Swift/真实 Agent/原生 UI 和原生 Host 材料路径。没有新增失败结果，也没有将未执行记为通过。
