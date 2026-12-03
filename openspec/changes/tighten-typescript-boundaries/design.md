# TypeScript 迁移工程设计

## Context

仓库已有应用、运行时、测试、工作台、Catalog/Runner 和正式资源分发器。问题是检查边界不完整，不能通过新增产品状态或运行时控制面解决。TypeScript 配置负责静态约束，生产者合约负责数据含义，分发器负责从维护源码到既有执行材料的转换。

## Decisions

1. 根 `tsconfig.json` 的 references 是检查项目入口。应用、Node、测试和工作台各自匹配实际执行环境，并继承 `tsconfig.base.json`。保持第三方声明的既有 `skipLibCheck` 边界，不将本次迁移扩成依赖库修复。
2. 严格基线包含 `strict`、`noImplicitAny`、`noUncheckedIndexedAccess`、`exactOptionalPropertyTypes`、`noImplicitReturns`、`noImplicitOverride`、`noFallthroughCasesInSwitch`、`noUnusedLocals` 和 `noUnusedParameters`。不能新增 any、忽略诊断、扩大排除范围或用宽泛断言换取通过。
3. `quality/typecheck.ts` 复用编译器的有效配置和实际检查文件，验证生成类型，再执行所有 references。扫描维护源码并比较实际覆盖；新增遗漏源码或普通 JavaScript 源码使入口失败。例外来自冻结格式登记、固定外部程序 fixture 和内容寻址材料的现有责任，不维护普通测试白名单。扫描范围以当前检查根目录为准，跳过 `.sdable` 受管控制目录及其嵌套 worktree，避免将其他检出的 TS/JS 误判为当前维护源码；直接以某个 worktree 为检查根时，仍检查其自身维护源码。
4. Catalog 与 maintenance 类型从原 JSON Schema 生成；工具类型保持 Rust 来源。普通对象类型属于现有生产模块，消费端引用其公开类型，不建立平行协议权威。对不可信输入保留其既有读取和验证边界。
5. 分发复用 `stageNodeSources`，将独立模块转译成 `.mjs` 并保留目录关系、相邻资源、动态导入和子进程入口。冻结解码器按原字节复制。开发路径和分发路径分别验证，不将分发 JavaScript 误判为未迁移源码。
6. 类型补全不增加默认值、拒绝条件、错误重包装或恢复分支。对类型暴露的问题先比对真实生产者和原始 Git 基线。Cua 结构化 elements 的 index 已经由固定版本生产者保证，修正不合协议的 fixture；不能删除正确校验掩盖 fixture 错误。
7. 测试保留原用例、断言和失败语义。已有失败通过独立原始基线复核后记录，不能称为通过，也不为迁移擅自修改旁路产品逻辑。

## Batches and ownership

- 公共配置、生成类型、统一入口、Catalog 和文档由主 Agent 归集。
- runtime 与 scripts 在同一责任组内审查类型及分发，防止不同调用方建立平行转换规则。
- 应用、工作台和测试按互不重叠文件责任完成类型适配。共享接口先完成，再验证调用方。
- 主 Agent 执行统一验收、审查最终差异并收束 commit。所有施工使用独立 worktree；不触及主工作区的并发材料。

## Validation and limitations

验证同时覆盖编译诊断、实际源码覆盖、检查入口故障回归、Schema/Rust 新鲜度、源码与分发执行、测试边界、冻结源摘要、受影响契约/界面测试和 OpenSpec/coverage。

所有结果按实际执行记录，区分通过、基线失败和未执行。工程检查不替代安装后的原生 App、真实 Provider、真实桌面 Cua、正式签名发布或 Human Accept。本次仍处于外部工具执行的 manual-governed 开发边界。
