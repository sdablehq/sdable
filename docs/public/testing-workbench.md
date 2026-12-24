---
type: Engineering Capability
title: 本地测试工作台
description: 按 OpenSpec 场景维护测试范围，在冻结材料上执行并查看本地结果。
tags: [sdable, testing, engineering]
status: draft
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: behavior
    resource: ../../openspec/specs/release-verification/catalog/spec.md
    title: Current 场景中心测试工作台行为
  - id: existing
    resource: ../../openspec/specs/release-verification/run/spec.md
    title: Current Release 验证执行与结果行为
  - id: placement
    resource: ../../openspec/specs/release-verification/distribution/spec.md
    title: Current 测试位置与验证证据边界
  - id: repository
    resource: ../../quality/contracts/workbench-api.md
    title: 工作台工程接口
  - id: commands
    resource: ../../package.json
    title: 仓库测试命令
  - id: typecheck
    resource: ../../quality/typecheck.ts
    title: 测试库 TypeScript 验证入口
  - id: type-policy
    resource: ../../tsconfig.base.json
    title: 共享 TypeScript 严格检查配置
---

[English](en-US/testing-workbench.md) · [文档首页](index.md)

# 能力与责任边界

测试工作台以 Current OpenSpec 的 Spec → Requirement → Scenario 全量目录为入口，显示要求正文、测试关联和执行证据。目录包括暂时没有可执行测试的场景。关联只说明某个 Test Definition 指向该行为；测试执行结果保留自己的粒度，不能因为一个命令组通过就推断每个关联场景得到独立证明。行为权威为 release-verification Current；本文不替代 OpenSpec，也不表示完整测试、Ready 或 Human Accept 已通过。[^behavior][^existing]

仓库中的 `quality/catalog/definitions.json` 是测试定义、逐场景维护基线和测试集的单一可写 Catalog。Catalog v1 拒绝开发期同号旧结构和 Gate 配置；旧整份 JSON 编辑入口已移除。`quality/contracts/supplemental.json` 登记工程 zone，不定义产品行为。Catalog 记录测试意图与绑定，本地 Run 记录执行事实，Allure 只是可重建的只读视图。[^repository]

单元测试默认放在被测源码附近，并按语言原生约定编译发现；Rust 独立测试文件首行使用 `#![cfg(test)]`，owner 仍通过 `#[cfg(test)] mod tests` 接入。集成、端到端测试与共享 Catalog、Runner、fixtures、reports 留在 `quality/`。已发布迁移步骤按身份、owner、来源、目标及顺序保留合约与历史审计字段，源码字节不再作为测试装配或正常读取门禁。这描述文件归属，不证明测试运行结果。[^placement]

| 层次 | 能证明什么 | 不能单独证明什么 |
| --- | --- | --- |
| 编译发现 | 测试模块或测试文件进入测试构建 | 用例已执行或通过 |
| 执行命令 | Catalog/Runner 实际选中并运行的命令与过滤范围 | 命令产生了通过结果 |
| 结果证据 | Runner 持久化的框架叶子或步骤回执及其状态 | 未执行用例通过，或真实桌面/Agent 已验收 |
| 正式产物隔离 | 生产构建与包检查排除了测试实现和测试运行时 | 测试构建中的测试结果 |

# 输入与结果

目录按 Spec、Requirement、Scenario 逐层浏览，输入即筛选；待维护视图只显示需要处理的场景及其祖先。准备状态收敛为待维护与已完备，已完备要求全部测试绑定可执行且基线同步，不代表执行通过。待维护和执行异常冒泡到父级。每个场景保留 Current 与维护基线的 Requirement/Scenario 正文，分别标记新增、修改、移除和测试缺口；唯一同文标题变化只提出重命名建议，不自动搬移绑定或沿用旧证据。父 Requirement 文本变化会影响其全部子场景；维护器整体处理父文本涉及的全部子场景，避免只清除部分待维护状态。每层都可快捷执行其关联范围，使用默认选项并保留同样的执行校验与冻结依据。[^behavior]

测试集保存验证范围。`fast` 初始选择源码单元、轻量契约和静态检查，使用 Vitest 原生发现；完整 Core/Host 工作空间编译归入 `full`，`full` 初始覆盖全部范围，之后两者和自定义测试集一样可编辑。范围在 Spec → Requirement → Scenario 树中级联选择，也可加入没有产品场景关联的工程检查；清空选择不会默认为全部；每次运行冻结实际选中的场景与定义。执行能力、worker/CPU/内存/Provider 预算、总时限、重复次数与失败策略由独立的运行选项控制，测试集名称不决定这些选项。没有命中成员、缺少可执行测试、未覆盖或过期关联都不会显示为通过。[^behavior][^repository]

# 使用入口

在已安装仓库锁定依赖和工具的 macOS 开发环境中运行：

```sh
pnpm quality:setup
pnpm quality:workbench
```

工作台默认监听 `127.0.0.1:4174`，`SDABLE_WORKBENCH_PORT` 可更改端口。稳定命令 `pnpm test:fast` 使用当前 `fast` 测试集，`pnpm test:full` 使用当前 `full` 测试集；例如 `pnpm test:fast --workers 2 --no-report` 将执行参数传给同一 Runner。调用者无需指定 Runner 源文件路径，通用 `pnpm check` 继续提供列表、定向选择、coverage 与报告操作。CLI 与工作台调用同一 Runner；工作台只显示与请求操作有关的表单、结果和诊断，不提供手工编辑整份 Catalog 的入口。前端产物在 `.test-results/workbench/`，不写入产品 `dist/`。[^repository][^commands]

场景维护由用户点击维护发起。服务端冻结完整待维护差集，对可处理部分自动分批调用本机已安装、已认证的 Codex 非交互只读任务，取得结构化候选；搜索和界面剪枝不改变维护范围。不可自动处理的部分保留原因；它不是 Sdable 产品的 Agent 连接，也没有通用 Agent 原生维护协议。工具对范围、现有责任、源码路径、结构和并发 revision 做校验；新的可执行材料先写入 `quality/generated/` 的内容寻址文件，再按批通过 Catalog CAS 发布引用，后续失败、取消或冲突不抹除已提交部分。维护接口生成由 Vitest 原生发现和执行的独立测试，并仅替换自身生成的单场景测试；共享、手写、多步骤及需要原生界面或 Agent 执行的测试返回未解决原因。发布前校验失败时保留原定义和待维护状态；发布回执不确定时保留可能已被引用的材料并显示未确认。已更新只表示 Catalog 事实改变，仍需新 Run 验证；Agent 不写入通过结果。[^behavior][^repository]

# TypeScript 工程检查

开发命令要求 Node.js 24 或更新版本，仓库维护的脚本直接执行 TypeScript。`pnpm typecheck` 检查业务与构建项目；Catalog 的 `typecheck` 调用 `quality/typecheck.ts`，通过测试侧 solution references 检查业务及测试项目。两者都复用 TypeScript 原生项目引用与生成类型检查，业务入口不依赖测试目录。[^typecheck][^commands]

各执行环境继承 `tsconfig.base.json` 的严格配置。测试编译、功能执行和正式产物隔离分别提供证据，不能相互替代；测试目录缺席时，正常业务类型检查、前端构建与 Host 编译仍须可执行。[^typecheck][^type-policy]

JS/TS 用例使用 Vitest 原生 projects、hooks 和 fixture。公共浏览器及应用材料由初始化准备，文件专属服务在 `beforeAll` 准备，场景消费资源并隔离数据。Rust 使用 Cargo/nextest；macOS 原生 Host 主线程和外部 Agent 保留明确的驱动边界。测试入口不改变 Sdable 生命周期，也不推断 Human Accept。[^repository]

# 执行、历史与支持范围

Definition 通过平面 materialInputs 选择外部材料 owner。toolchain、Chromium 与固定上游发行的 Tilt 可按声明受控准备；App、Host、Preview 与 OpenSpec 产品材料由既有构建 owner 预先产出，测试 Run 只验证、快照并消费其冻结描述。缺少材料会保留 environment-unavailable，不自动构建完整产品或回退旧 staged 输出。用户安装工具、认证会话与远程端点保留为未冻结外部能力；独立 native live 的隔离 test App 构造仍是明确的独立路径。[^behavior]


Runner 冻结代码、Spec、Catalog、所选成员与适用工具，保留 Git 和材料摘要，并用独立 Run 目录记录摘要、事件、原始输出和框架回执。Run v1 保存实际范围、选项、结果和失败或清理事实。后续 Catalog 编辑不改写旧 Run；开发期 Run（含同号旧 v1）按过期处理并保留原件，不补造逐场景版本或新验证结论。结果使用 Run 的冻结层级组织，失败及跳过、未实现、环境不可用、超时、取消、不完整等异常沿祖先冒泡，与通过分开显示。共享测试的多处关联不会增加执行次数。报告生成失败也不改变本地 Run。[^repository]

当前共享入口是仓库 CLI 和本地工作台。已接通的过渡维护调用仅使用本机 Codex CLI；其他 Agent 没有独立维护协议。原生桌面、真实 Provider 和升级恢复各有自己的受控测试定义与前置环境，本机 Codex 测试专用维护调用已在隔离夹具中完成生成、应用及正反例执行验证；这不证明 Sdable 正式 Agent 连接、原生 App 或升级恢复的本轮验收，不能用 Catalog 校验、浏览器夹具或代码测试代替。Sdable 产品界面、Core、Host 与正式 Agent 连接不属于此工作台。[^behavior][^repository]

[^behavior]: Current 定义场景目录、可编辑测试集、受限维护与冻结执行的行为和失败语义。
[^existing]: Current 保留本地结果权威、真实执行粒度、资源隔离和独立报告边界。
[^placement]: Current 约束单测位置、稳定迁移步骤身份、实际执行证据与正式产物隔离。
[^repository]: 工程接口记录 Catalog、Runner、HTTP 与结果的实际边界；执行支持仍以单次 Run 回执为准。

[^typecheck]: 统一入口核对生成类型、项目诊断及实际源码覆盖；执行结果由对应 Run 单独记录。
[^type-policy]: 共享配置控制自维护源码的检查自由度；各子配置保留自己的模块与运行环境边界。

[^commands]: 两个公开命令只选择当前同名测试集，参数与执行结果继续由同一 Runner 处理。
