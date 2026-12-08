# release-verification/distribution Specification

## Purpose

定义测试装配和正式产物的隔离边界，以及工作区准备与独立发行归档如何按照实际输入和签名材料接受验证。发行方据此区分制品准备、本机安装、运行和远端发布各自能证明的结果。

## Requirements

### Requirement: 测试工程和正式产物有明确边界

测试定义、统一执行、报告、集成测试与端到端套件 SHALL 集中在 quality/。单元测试 SHOULD 位于被测源码附近，并 SHALL 使用语言原生的测试模块或测试文件约定；Rust 单元测试 SHALL 经 cfg(test) 接入被测模块，不得为测试扩大生产 API。普通单元测试入口 SHALL NOT 依赖逐文件手工白名单或源码目录许可清单。JavaScript / TypeScript 测试文件 SHALL 按 `.test` / `.spec` 后缀或 `test` / `spec` 文件名及对应语言扩展名识别，不因所属目录尚未登记而拒绝；文件命名 SHALL NOT 单独证明单元或集成测试归属、实际执行或生产隔离。开发自动化等真实跨边界接点 SHALL 保持明确的编译与权限约束，正式产物 SHALL 排除测试实现和测试运行时。

#### Scenario: 迁移与产物检查

- **WHEN** 新增测试文件或生产构建
- **THEN** 边界检查 SHALL 校验测试构建隔离、目标存在性和实际产品依赖，拒绝测试运行时进入正式产物
- **AND** 测试文件搬迁 SHALL 保留原有用例身份、断言与失败语义，普通单测就近放置 SHALL NOT 被认作目录侵入

#### Scenario: 测试装配保留已发布迁移步骤身份

- **WHEN** 调整已登记持久数据转换所属模块附近的私有测试
- **THEN** 转换步骤的身份、owner、来源、目标和顺序 SHALL 保持既有合约，历史审计字段 SHALL 原样保留，正常重构 SHALL NOT 刷新已发布摘要
- **AND** 发行验证 SHALL 以转换 owner 提供的步骤及读回证据为依据，不得以源码字节或审计 checksum 设立测试装配及交付门禁
- **AND** 验证 SHALL 分别记录语言原生测试发现、实际执行结果及正式产物隔离；历史审计材料 SHALL NOT 被改写为当前执行证据

#### Scenario: 新增普通单元测试无需登记文件清单

- **WHEN** 开发者按语言原生约定在被测模块附近增加单元测试
- **THEN** 对应测试命令 SHALL 通过正常模块装配或测试发现执行该用例
- **AND** 质量检查 SHALL NOT 要求同步另一份普通测试入口路径清单或源码目录许可清单，也不得用目录登记代替测试执行证据
- **AND** 符合文件命名约定的测试 SHALL 在新增模块目录中得到相同识别；生产依赖测试工程的检查 SHALL NOT 因源码目录未登记而跳过

#### Scenario: 就近单测不触发产品发布

- **WHEN** 变更仅涉及源码附近按约定隔离的独立单元测试文件
- **THEN** 系统 MUST 将其视为测试工程变更，不仅因所在源码目录要求 App 或 Preview 发布声明
- **AND** 同次变更中实际生产源码或构建行为的修改 MUST 继续按原产品归属判断发布影响

#### Scenario: 源码错误在昂贵构建前发现

- **WHEN** 打包流程发现测试源码边界无效
- **THEN** 流程 SHALL 在启动 Tauri 编译前失败并给出具体原因
- **AND** 源码检查通过后，正式产物检查 SHALL 仍在构建完成后独立执行并能否决不合格产物

### Requirement: Sdable 工作区准备共享应用材料

Sdable SHALL 在干净工作区安装锁定的 Node 依赖和 Apple Silicon macOS 的锁定 Cargo 依赖。Setup、开发与构建 SHALL 通过同一入口准备 App 随附的 OpenSpec、MCP Host 和第三方声明。发行声明的严格检查由发布入口执行。

#### Scenario: 共同准备入口失败或完成

- **WHEN** 在干净工作区运行 `pnpm run setup`
- **THEN** 任一依赖或资源步骤失败 SHALL 阻断后续步骤；成功时 dev/build 可使用同一资源入口
- **AND** Setup SHALL NOT 启动 Preview、修改 Service 配置或授予资格，也不构建独立 Preview Bundle、生成签名密钥或执行发布

### Requirement: 独立交付 Preview 归档与材料声明

Web 与 Tauri Preview SHALL 各按自己的候选版本生成完整签名产物。Service 协议变化需要修复时，发行方 SHALL 交付更高版本，归档中的协议声明、实际入口与必需材料须相符；已发布的同版字节 SHALL NOT 被覆盖。

#### Scenario: 单独发布一个 Preview

- **WHEN** 仅一个已支持 Preview 更新
- **THEN** 打包工具 SHALL 按该 Bundle 身份生成并签名归档，记录大小、协议与摘要，保留另一个 Preview 的版本与产物，App 无需随同发版

#### Scenario: 打包输入改变后生成完整修复归档

- **WHEN** 模块闭包、原生目标或运行资源改变，包括从旧 Service 协议交付更高版本的修复
- **THEN** 装配工具 SHALL 根据实际输出生成版本 1 材料声明，记录支持的组件身份、入口与包含入口的必需文件，全部使用归档内安全的相对路径
- **AND** 声明与实际配置、执行入口 SHALL 随完整归档接受大小、签名与摘要保护，不能只改版本或给旧归档补写声明

### Requirement: 公开源码导出检查 Current Spec 正文

公开源码导出 SHALL 检查当前 `openspec/specs/` 下各能力的 `spec.md` 正文。除已允许的协议版本外，发现实现版本模式 SHALL 报告文件、行号并阻止导出。

#### Scenario: Current Spec 出现版本模式

- **WHEN** 执行 Current Spec 版本检查
- **THEN** 检查 SHALL 仅根据本次 Spec 正文和所属能力的协议例外判定，覆盖当前目录中新建的 Spec
- **AND** 迁移箭头、实现版本字段等未获允许的标记 SHALL 使检查失败

### Requirement: 首版公开源码发布绑定同一 tree ID

首版公开源码 SHALL 在独立导出的单提交树上完成 setup、typecheck、build、Catalog list、coverage、`fast`/`full` 首版必需项与 `release:check`，并将结果、文件清单、摘要、存储锁和许可处置绑定到同一 Git tree ID。任何必需项失败、结果缺失或 tree ID 不一致 SHALL 阻止发布。

#### Scenario: 首版必需检查全部通过

- **WHEN** 独立导出树执行首版必需检查
- **THEN** setup、typecheck、build、Catalog list、coverage、`fast`/`full` 与 `release:check` SHALL 全部通过
- **AND** 原始结果 SHALL 与同一 tree ID 一同记录

#### Scenario: 树与结果不一致阻止发布

- **WHEN** 结果绑定到另一棵树，或必需项缺失、失败、被跳过
- **THEN** 发布 SHALL 被阻止
- **AND** SHALL NOT 用工作树、旧导出树或部分日志替代

#### Scenario: 18 个发布场景逐项有结论

- **WHEN** 首版发布验收开始
- **THEN** 18 个发布场景 SHALL 逐项记录通过、失败或明确不适用及依据
- **AND** SHALL NOT 用旧治理声明处置表替代

#### Scenario: 许可与品牌处置完成

- **WHEN** 导出树包含第三方材料
- **THEN** 6 项缺失许可正文 SHALL 逐项补齐或给出不适用依据
- **AND** `THIRD_PARTY_NOTICES.md`、`TRADEMARK.md` 与品牌复核 SHALL 与导出树一致

#### Scenario: 原生与真实 Agent 验收

- **WHEN** 发布声明支持原生 App 与真实 Agent
- **THEN** 签名安装包、公证、公开下载、原生 App 回读与真实 Agent 路径 SHALL 分别记录结果
- **AND** fixture、浏览器或单元测试 SHALL NOT 替代上述验收

### Requirement: 按产品建立唯一发布候选

GitHub 发布工作流 SHALL 为 main 上每个已开放产品维护至多一张打开的 Release PR，自动运行和维护者主动请求共用该候选。

#### Scenario: 主分支积累产品变更

- **WHEN** 可发布的产品变更合入 main
- **THEN** 工作流 SHALL 按产品配置新建或刷新 Release PR；后续同产品变更进入同一张 PR。首版暂缓的 Preview 保持暂缓，日常贡献无需登记产品标记。

#### Scenario: 维护者主动准备候选

- **WHEN** 维护者在「准备发布」选择一个已开放产品
- **THEN** 工作流 SHALL 返回已有候选；仅含目录外共享改动且没有候选时，SHALL 以该产品发布基线至当前 main 的全仓变更补建候选。重复或并发请求返回同一 PR，空区间显示没有新增提交。

### Requirement: 维护者在发布候选中定稿版本和说明

Release PR SHALL 提供产品版本、全仓审阅范围、用户可见的更新说明及版本一致性结果，以合并的版本文件和 CHANGELOG 为交付依据。

#### Scenario: 核对完整发布范围

- **WHEN** 维护者打开候选
- **THEN** PR SHALL 显示产品上次公开发布的 tag、本次目标 SHA 和完整区间链接；首发 SHALL 展示并包含经审定的公开源码起点。

#### Scenario: 人工定稿后有新提交

- **WHEN** 维护者在候选分支提交版本或说明修订，随后 main 又有变更
- **THEN** 自动刷新 SHALL 保留人工修订并提示新增范围。合并检查 SHALL 验证最终版本文件、CHANGELOG 版本和产品镜像一致；失败时指出具体文件。

### Requirement: 交付与合并提交对应的 App 安装包草稿

App Release PR 合入 main 后，发布工作流 SHALL 从其合并提交构建生产 DMG，交付同版本的 GitHub Release 草稿，供维护者验收和公开。

#### Scenario: 合并后从草稿下载已验证的安装包

- **WHEN** App Release PR 合入 main，生产签名、公证及最终包验证通过
- **THEN** 对应版本草稿 SHALL 提供通过验证的 DMG，显示合并 SHA、定稿说明、附件名、SHA-256 和构建记录。工作流 SHALL 校验远端附件摘要并给出草稿链接；公开由维护者触发。

#### Scenario: 生产验证失败

- **WHEN** 签名、公证或最终包验证失败
- **THEN** 工作流 SHALL 报告失败阶段并停止上传；修复运行条件后可对原提交重试。

#### Scenario: 附件上传中断或交付重复触发

- **WHEN** 上传结果未知或同版本交付重试
- **THEN** 工作流 SHALL 回读版本、目标提交及附件；相同提交和摘要复用既有结果，缺件使用同次验证材料续传。材料过期且远端无附件时可从原提交重新构建验证；目标或摘要冲突时保留已有资产并报告差异。
