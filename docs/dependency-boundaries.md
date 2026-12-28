# 依赖边界

[Windows 与 macOS 工程约束](../openspec/changes/support-windows-macos/engineering.md)列出当前平台检查的范围、双端测试矩阵及新增功能和修复的验收方法。可从[现状与目标对照](../openspec/changes/support-windows-macos/design.md)查找每类系统操作的归属。

[依赖清单](../quality/config/dependency-scopes.ts)声明每个包或模块的层级和允许直接使用的其他范围。第一项是层级，后面每一项都是有方向的依赖。没有登记的新范围、未声明的跨范围依赖和违反层级的声明都会失败。同层也需逐项声明。

| 层级 | 可声明的依赖 | 当前例子 |
| --- | --- | --- |
| `generic` 通用 | 通用 | Git 工作树、进程控制、诊断来源链、传输、材料包、文件锁、Node 探测、预览协议及三个 TS 基础包 |
| `shared` Sdable 共享 | 通用、共享 | 运行实例、预览采集文件、材料引用扫描、错误目录 |
| `product` 业务及组装 | 通用、共享、明确列出的业务模块 | Experiment、交付、桌面应用、预览适配器、构建组装 |

Core 与 Host 都含多种职责，包的声明与内部模块的声明分别核对。Core 不能引用 Host。Host 能使用 Core，但每个模块仍须声明可调用的 Core 模块。现有混合模块按业务层处理，直到能证明更小的边界成立。

## 平台边界

运行 `pnpm check:architecture` 检查仓库，运行 `node quality/node_modules/vitest/vitest.mjs run quality/cases/scripts/dependency-boundary.vitest.test.ts` 核对反例。新增能力同时提交允许与禁止的调用示例。

- Preview 在 `tauri/<模块>` 和 `web/<模块>` 登记专属范围，其余源码归属原包。普通 Tauri 编排只能经平台入口访问 Windows 状态监听。普通 Web 调度不能构造隔离 Host，底层引擎也不能反向引用调度。绑定和退出恢复由隔离 Host 组装。
- 凭据后端限于 `host/agents/adapter_process/credentials`。验收探针向适配器注入测试条件。原生工具清单只能由能力模块读取，调用者使用当前平台的目录。
- 针对生成资源和 Cargo 示例可按完整文件路径登记允许的边。不要为单个文件开放整个应用包的引用。

## 新增领域

1. 在清单中用仓库相对目录声明 Rust crate 或 TS 包。Rust crate 要加入根 Cargo 工作区。新包没有本地依赖时也要写明层级。
2. Core 与 Host 的 `src` 顶层模块分别登记为 `core/<模块>` 和 `host/<模块>`。前端 `apps/desktop/src` 登记为 `ui/<模块>`，其中每个功能目录单独登记为 `ui/features/<领域>`。普通子目录继承所属模块。独立子领域在清单中登记更具体的路径，例如 `core/session/history/exploration`。[归属函数](../quality/checks/dependency-policy.ts)取最长匹配路径，子领域与父层之间的两个方向都需显式许可。
3. 列出最小直接依赖，并核对反向调用是否必要。例如 `core/experiment` 只使用 `core/error` 和 `crates/material-bundle`。直接导入 `crate::authority::AttemptId` 会报告源文件、来源范围、目标范围和导入路径。
4. 遇到越层依赖时先拆出可独立验证的机制，再由领域提供输入并处理结果。检查器不读取文件或符号豁免清单。涉及同层依赖时也应说明为什么需要它，并补一个越界时会失败的例子。

桌面端的品牌组件和项目列表直接读取同一份[品牌图形参数与配色](../assets/brand/lockup.ts)。品牌资源包独立于桌面应用，不能反向导入界面组件。

一个领域应该有独立的登记入口。新领域放进既有目录时应先拆出作用域，避免继承整个上层模块的权限。能搬到底层的约定应提取成独立类型或操作。运行实例保留工作标识、入口、版本和代次，只有交付侧的 ServiceRuntimeRef 将 Attempt 和服务映射为运行身份。把 AttemptId 放回运行实例会触发回归测试。

## 这次拆分的五类依赖

原检查按来源文件和引用计数。同一个类型和它的构造方法可以分别计数。下表列出曾经需要豁免的 33 项，便于后续评审相似改动。

| 范围 | 原条数 | 现在的分工 |
| --- | ---: | --- |
| 预览采集 | 10 | [文件操作](../apps/desktop/host/src/preview_capture_files.rs)校验目录、文件身份和发布标记。[交付适配](../apps/desktop/host/src/preview_captures.rs)选择运行目录并按项目、尝试、服务和登记路径判断归属。无法判断时保留文件。 |
| 材料引用 | 9 | [工作记录](../crates/sdable-core/src/work_storage/materials.rs)与[变更历史](../crates/sdable-core/src/authority_storage/materials.rs)各自选择要保留的记录，在同一只读事务内调用[共享扫描](../crates/sdable-core/src/material_references.rs)。扫描器只处理选出的 JSON 内容。 |
| Node | 8 | [探测](../crates/sdable-core/src/node_runtime/probe.rs)接收执行器和错误描述。[运行时选择](../crates/sdable-core/src/node_runtime.rs)绑定应用诊断，[配置存储](../crates/sdable-core/src/configuration_storage.rs)持有设置键。 |
| 命令、存储、Git 与进程 | 4 | [通用诊断](../crates/sdable-core/src/diagnostics.rs)保留原始错误、附带错误和传输格式。[领域转换](../crates/sdable-core/src/error.rs)决定如何处理具体业务失败。[变更清理](../crates/sdable-core/src/authority/cleanup.rs)决定使用哪一种工作树清理依据。 |
| 构建与界面 | 2 | 桌面助手和构建工具共用 [npm 操作](../packages/node-operations/src/registry/registry-operation.ts)。Rust 与界面读取同一份[错误码与双语文案](../contracts/errors/catalog.json)。 |

## 验证

在仓库根目录运行。仅检查依赖时用第一条，第二条同时验证合成工作区的违规样例，第三条还包含原有测试隔离和 Provider 归属检查。

```sh
pnpm check:architecture
node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality quality/cases/scripts/dependency-boundary.vitest.test.ts
node quality/checks/check-quality-boundary.ts
```

[测试](../quality/cases/scripts/dependency-boundary.vitest.test.ts)由现有 `vitest-node` 的 `quality` 项目发现，进入当前 fast 与 full。仓库检查读取 Git 已跟踪和未忽略的新文件。需要本地 Node 依赖和 Cargo 缓存。解析助手在独立的 [Cargo 工作区](../quality/checks/rust-imports/Cargo.toml)以锁定版本离线运行，只编译解析器。首次离线使用前需要准备锁定的依赖。

[合并检查](../.github/workflows/dependency-boundaries.yml)在拉取请求和合并队列中运行与本地相同的规则和失败样例，无需历史基线。仓库规则集应将 `Rust and TypeScript dependency boundaries` 设为必需检查。修改清单与检查器仍需评审。

## 检查范围

- Rust 用 `cargo metadata --offline --no-deps` 读取工作区声明，包含改名、可选、特定平台、构建和开发依赖。用 syn 解析生产源码的分组导入、重导出、显式 crate 路径、外部 crate、常量路径的文件包含和顶层模块声明。单独测试文件和 `#[cfg(test)]` 模块不参与源码检查。
- JS 与 TS 检查包依赖、构建清单中的本地原生目标、JSON 格式的 tsconfig 项目引用和路径映射。Vite 解析生产源码中的导入、类型引用、重导出、字面量动态导入、require 和基于模块地址的静态 URL。解析器按语法处理依赖，说明文字和普通字符串不会产生引用。
- 这是直接依赖检查。它不展开 Rust 宏、不做完整符号解析，也不追踪间接重导出、运行时拼接路径、任意构建脚本、外部包的传递实现或业务字段语义。已有模块内新增的普通文件继承该模块已声明的依赖。产品资格、资源归属和清理安全仍需独立行为测试。
