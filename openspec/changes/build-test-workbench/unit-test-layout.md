# 就近单元测试与测试工程边界

状态：本节实现与验证由本轮追加记录收束；产品行为仍以 Current 与本 Change 的 delta 为准。

## 决策

单元测试默认放在被测源码附近，Rust 使用受 cfg(test) 保护的模块声明，保留私有访问和已有用例身份。集成测试、端到端套件、通用 fixture、Catalog、Runner 与报告继续由 quality/ 管理。独立 Rust 测试文件首行统一使用 `#![cfg(test)]`，由编译器排除生产构建。普通测试入口不再维护第二份路径白名单，也不在脚本里重新解释 Rust 模块树或 cfg 表达式。

Cargo 使用 Rust 模块树编译并发现已接入的测试函数；它不会按任意 tests.rs 文件名扫描未声明的源文件。此处复用语言机制，不新增测试发现器。参考 [Cargo tests](https://doc.rust-lang.org/cargo/guide/tests.html)、[test targets](https://doc.rust-lang.org/cargo/reference/cargo-targets.html#tests) 和 [Rust 测试模块与私有访问](https://doc.rust-lang.org/reference/visibility-and-privacy.html)。

测试源码布局、执行选择、测试结果和产物隔离分别有现有责任：模块/文件约定决定编译装配；Catalog/Runner 选择命令；测试框架及 Run 记录结果；构建前源码检查和构建后产物检查约束隔离。文件存在、目录合规或通过边界检查不代表执行或通过。

## 保留边界

迁移身份不得因测试整理发生变化。既有迁移会对部分完整源码字节计算摘要，本轮保持这些原字节、兼容性 lock 和历史请求身份。可保持原模块声明的测试正文就近；确实被历史摘要锁定且无法只移动正文的入口，保留已有路径及用例结构，不为目录统一新增转发层或改写迁移协议。正式 v1 基线纯化仍属独立任务。

开发自动化的编译条件、权限限制和正式产物排除规则继续有效。普通生产代码依赖测试工程仍应失败。普通 cfg(test) 单元测试不需要逐文件许可，也不因为靠近源码而扩大生产 API。

## 验证计划

- 对照搬迁前后的用例身份、断言正文及迁移摘要，证明不是删掉测试消除失败。
- 编译并执行受影响 Core、Host、Preview 集成 crate 的单测；保留显式 ignored/live 边界。
- 正例：新增未登记的就近单测通过正常模块树执行与边界检查。
- 反例：缺失或不构成测试隔离的 cfg、缺失目标、生产依赖测试工程和正式产物自动化 marker 仍拒绝。
- 打包源码检查前置，验证其失败时不启动昂贵构建；构建后产物不合格仍返回失败。
- 复查 OpenSpec、coverage、源码大小、写入点边界与实际 App 打包结果。使用独立 worktree，合并前保护 init 并发改动。
