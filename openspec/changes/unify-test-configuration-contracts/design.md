# 设计与责任边界

## 施工顺序

1. 全量审计并删除具体源码匹配测试。先删除纯源码匹配文件；混合文件保留实际执行行为与最小 Scenario 证据。同步清理 helper、Catalog 和空步骤，记录覆盖损失。第一批验证、独立审查、独立提交后再施工下一批。
2. 对剩余测试收敛配置和数据来源。复用原生模块解析、测试框架 fixture 生命周期和既有 material-inputs；不另建执行器、文件白名单或第二依赖图。
3. 单独收束 Rust include! 编译 fixture 装配与 UUID 类型问题。按真实 owner 和合约修复，不关闭工程门禁、不使用类型强转消除错误。

## 配置与数据责任

测试配置负责源码入口、模块解析、执行资源和来源接线；包依赖仍由实际 package owner 声明。业务数据格式、文件布局和序列化由最近的数据 owner 拥有，测试配置不复制这些规则。消费者读取 owner 交付的类型化资源，不独立猜路径或重复填写可推导字段。

静态模块 import 和 fixture 必需输出在类型检查/配置构建期验证；模板字符串中的 import 无法获得此保证，保留的实际浏览器入口需进入正常 TS/TSX 编译。文件权限、写入失败、子进程中断和外部产品缺失仍在运行时由 owner 报告，不能冒称编译期已证明资源实际存在。

## 删除边界

删除读取具体实现源码再断言写法、私有结构或字节的测试，包括换成 AST 后仍表达同一约束的变体。保留编译/类型/通用工程政策检查、解析器的输入输出测试、真实序列化/协议/持久化行为及正式产物隔离。零残留审查是本次工程检查，不新增锁死源码写法的永久测试。

不删除 OpenSpec 产品 Scenario，不按删除数量重造测试；失去的证据如实记为缺口。历史来源、已发布摘要和旧 Run 不重写。覆盖关联只表达剩余实际测试能支持的范围，Scenario 关联不代替实际执行证明。

## 验证边界

每批独立记录静态/编译检查、实际执行命令、真实结果和未验证层。已有 UI/Core 失败、材料缺失与 coverage/scenarioBasis 缺口保留；若成为本批必要验收的实质阻塞，仅记录证据并报告，不自动扩张修复。

## 第二批实际收敛

仓库位置由 quality/config/test-paths.ts 的模块位置确定，原生框架共用该根；browser-fixture.ts 只组合现有 esbuild/Sass/tsconfig。真实入口和 mock 模块纳入原严格编译，邻近 fixture 工厂复用正式类型。Tauri observation-source.ts 只拥有实例布局，service-runtime 继续拥有数据格式与写入恢复；typed Cua fixture 与 Provider 共用来源。跨进程 JSON、权限与预产物存在性仍需运行时验证。实际验证及证据限制见 configuration-verification.md。

## 第三批实际收敛

acceptChange、recoverAccept 参数显式采用既有 string 命令身份，保持默认 UUID 生成与原结果回读；Rust private_accept 编译 fixture 以普通模块装配，继续作为 commands 的同级调用方并由专用 cfg 排除正常构建。文件内的两个 cfg 与外层 all 条件等价；普通 Host 编译及真实 E0603 共同验证该边界，不以源码匹配替代编译证据。

## 后续三批根因修复

第一批保留 Hook → desktop.invoke → errorReporter 的真实链路，仅在 IPC 边界模拟成功与失败；ProjectProjection 和 EvidenceBinding 使用真实类型约束生产者与消费断言。Evidence 读取当前 ChangeReadProjection，不维护旧 Project 证据副本或独立准入规则。优先复用已有 fixture 工厂；只有跨目录消费者确实需要时提取到最近共同 quality/fixtures 边界。

第二批将 Rust 枚举编译探针放回真实 Host/Agents 模块与 Cargo 构建上下文，合法转换复用邻近测试；负例必须命中预期类型拒绝且没有缺依赖等旁路错误。不新建依赖图、测试调度器或产品 API。

第三批按 scenario-centered-test-workbench 的已实施 delta 修正 Catalog 全局同步断言：结构无效拒绝；合法新增、修改、移除保持可观测维护状态；仅相关选择不能宣称完整通过。对 10 个窗口 Scenario 核对现有可执行行为证据与责任边界，再精确维护关联和基线；不能证明的场景继续待维护，不刷新全部 scenarioBasis。

各批先完成定向执行及真实类型/编译拒绝证明，再由全新独立 CR 审查，父级复验后单独提交；最后通过 Catalog 执行最终 fast。完整 Host、浏览器、原生 App 和真实 Agent 的验证范围分别记录。


第三批正式执行补齐了第一批同源 fixture 的遗漏消费者。窗口 fixture 的 Project summary 与 Change detail 分别由正式类型和同一 Evidence producer 构造，详情响应在其本地测试边界内对齐请求身份；窗口控制与业务产品代码不变。Cargo 探针复用 Runner 已有的 CPU 分配、每 Run 独立 target 和 shared-build 排他；Catalog 的 chat-activity 预算采用既有 Host 合同尺度，不另建调度器，也不把缓存运行耗时视为冷构建或内存测量结果。


真实 Cargo 编译探针还明确选择编译测试的 Tauri overlay：以既有应用构建上下文生成的 tauri.json 为权威，仅将 bundle.resources 置为空数组。标准 Tauri build script 与真实 Host 源码仍执行，发布资源不属于本例的证明范围；其验证继续由正式产物测试负责。该局部测试配置不接受任意外部 TAURI_CONFIG 成为第二配置权威，不改生产配置或扩张 fast 材料依赖。
