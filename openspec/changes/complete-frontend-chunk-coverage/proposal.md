# 补齐前端第一方源码的分包覆盖

## Why

当前生产构建的 `desktop-*.js` 为 510,438 字节，超过既有 500,000 字节门禁。该包积累了 221 个模块：现有领域分组只匹配部分源码，且使用浅依赖收集，未命中的语言、错误目录、共享组件与业务模块没有进入受体积目标约束的分组。只增加全局 `maxSize` 的实际构建仍输出相同超限产物。

## What Changes

- 复用现有 Rolldown 分组机制，增加低优先级 `app` 分组，覆盖仓库内实际进入构建的第一方模块并排除 `node_modules`。
- 从配置文件位置推导仓库根；不依赖执行目录，也不新增逐文件归属清单。
- 保留既有领域、Project Registry、vendor 的优先级、400,000 字节分组目标、浅依赖收集和执行顺序保护。
- 保留每个实际 JS 产物最多 500,000 字节、五个必需领域分组及正式产物隔离检查。

## Capabilities

无。本次是产品行为不变的构建调整，使用 `skip_specs: true`。复用 `release-verification` 的“工程检查没有产品 Scenario”，不创建产品 Requirement 或修改 Current。

## Impact

实现限于 `apps/desktop/config/frontendChunks.ts` 和 `apps/desktop/vite.config.ts`。复用既有 Catalog 与浏览器验收入口，不改变组件、Host/Core、依赖版本、持久数据或加载时机。此前各 Change 记录的超限结果保持历史事实。

## Design

构建 owner 负责模块进入分组及产物大小，领域代码继续拥有产品语义。Rolldown 原生的分组优先级和 `maxSize` 已满足需要，不新增运行时加载器或第二套分包器。官方 [手动分包说明](https://rolldown.rs/in-depth/manual-code-splitting) 说明 `maxSize` 是目标，单个过大模块仍可越限，因此最终产物门禁继续负责拒绝。

实施前的内存构建对比：当前 39 包、最大 510.44 kB；仅独立语言包 40 包、最大 359.80 kB；覆盖全部第一方模块 47 包、最大 216.53 kB，必需分组全部保留，未归组第一方模块为零。最后一种的总 JS 约 2.28 MB，静态导入关系未改变，不能据此宣称启动性能改善。

本次由外部工具执行 manual-governed 工程工作；构建、测试或 commit 不代表 Definition 确认、Ready、Human Accept、合并或发布。
