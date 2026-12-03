# Scenario coverage

| Scenario | 验证入口 |
| --- | --- |
| 返工现场变化时继续读取其他上下文 | Git 工作材料竞态测试、Host 返工现场测试、Core Agent Context 投影 |
| 依赖当前材料的 MCP 操作报告变化并保留结果边界 | MCP 工具结果、Ready 前置与结算测试 |
| Candidate Gate 运行期间材料变化 | Host `git_change_interrupts_candidate_gate_without_recording_a_pass_or_fault`，实际结算、回读原回执并核对 MCP 主消息（通过） |
| Git 变化伴随真实失败 | Git 材料、工具结果及次生处理失败测试 |

- Core Agent Context 20 项、错误传播 18 项通过。单项和批量都能读取同一版本的原文，返工现场变化按正常提示呈现。
- Host 定向 40 项及 Ready 回执 7 项通过，包含真实 Git 工作文件在精确读取中变化、随后稳定回读、Ready 正常继续、Candidate Gate 中断持久化和 Capture 清理失败保留原诊断。
- 扩展 Review 提交回归为 21 项通过、1 项失败。失败在 `evidence_review_submission/tests.rs:289`，同一断言在三个改动前保留的 Host 二进制中复现，涉及停止后的提交准入。最终生产 Host 编译检查通过。
- OpenSpec 差量和受影响 Current Specs 严格校验通过，当前 Scenario coverage 成功生成。
- 真实 Provider 自动续办尚待验证。最新 Host 测试重编译时，工作区并行修改的 ACP registry 改变了 `close_group_snapshot` 的参数，`registry_tests.rs` 当时仍使用旧签名。并行改动随后补齐了该测试签名。
