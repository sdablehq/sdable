# 统一问题清单

| 归组 | 现象与触发 | 已有证据/原因 | 责任与本次处理 |
| --- | --- | --- | --- |
| 实现形状成为断言 | 重构函数/模块写法后源码正则失败，甚至尚未运行行为 | 现有 chat-governance、preview-lifecycle 等读取具体源码匹配写法；不是行为执行证明 | 删除全仓同类测试与装配，保留有独立行为证明的混合部分 |
| 路径与模块解析分散 | 当前源码在 apps/desktop/src，测试仍从根 src 或旧 scripts 引用；字符串 TSX 编译延迟到运行期 | 最近浏览器复查存在旧路径与 React 解析失败；入口以 process.cwd 和 inline stdin 独立装配 | 测试配置和实际 package owner 收敛解析；剩余入口纳入真实编译 |
| 数据来源契约分裂 | fake-Cua list_windows 找不到 observation.json | fixture 生产者写 process.json，消费者独立读取 observation.json；动态导入后的手写类型断言未连接生产者 | 最近 fixture owner 共用类型化数据来源、生产与读取契约；配置只接线 |
| 独立基础检查 | Host lib.rs 编译专用 cfg fixture include! 命中源码门禁；desktop 测试 request 参数不能赋 UUID 推断类型 | include! 是编译负例 fixture 装配；acceptChange/recoverAccept 默认 crypto.randomUUID 导致参数推断差异 | 独立批次先确认正式契约，保留编译边界证明并修复装配/类型 |

无权扩张：UI 断言、交互超时、Core 历史六个失败及预产出 App/Preview 缺失，不因本次发现而自动修复。

第二批处置：源码根、真实入口及 observation producer/consumer 已统一；0 uncovered/0 untyped，UUID 两错仍按第三批单独处理。新增运行证据保留 preview-record 预产物缺失、preview-fixtures admission 不一致及浏览器行为失败，详见 configuration-verification.md；未扩大产品修复范围。

第三批已消除 include! 装配和 commandId 过窄推断：普通 Host 库编译、private_accept 的真实 E0603 拒绝、全量 TypeScript 均验证通过。完整编译门禁暴露未修改的 ActionCommit/ManagedExecution.execute fixture 漂移与 all-targets 错误，已记录为保留缺口，未扩张修复。

## 后续根因收束（2026-10-15，起点 e228e76ce）

用户授权对最后 fast 的五个失败按数据与错误边界、Rust 编译装配、Catalog 三批修复并独立验收、提交；每批使用全新 gpt-6.1-sol 施工与独立上下文 CR。前述保留失败中这五项现已进入授权范围，其他产品、完整 Host 与浏览器问题仍按原边界保留。

| 归组 | 已确认原因与受影响路径 | 共同修复边界 |
| --- | --- | --- |
| 数据与错误边界 | Draft mock 替换整个 desktop 模块并仍等待局部 setError；投影 IPC mock 漏 actionExecutions；Evidence 测试在通用字典上读取旧 admission 并重复保存旧 Project 投影数据 | 保留真实 invoke/reportError 链，仅模拟 IPC；fixture 生产者返回真实领域类型，Evidence 从当前 ChangeReadProjection 读取，同源生成需要的序列化输入 |
| Rust 编译装配 | enum-mapping 以裸 rustc 装配生产模块，漏 sdable_core；正例实测唯一 E0433，尚未证明枚举转换错误 | 使用真实 Host crate 的 Cargo 依赖与 Agents 模块边界，复用已有正例和编译诊断方式 |
| Catalog 语义与维护 | 全局 scenarioBasis 等于 Current 的测试断言与既有局部待维护语义冲突；另有 10 个窗口 Scenario 未进入维护基线且无关联 | 验证真实差集与选择范围隔离；核对窗口行为证据后维护有依据的关联，未覆盖或未验证的场景保持缺口 |

不得通过生产空数组兜底、恢复旧局部错误上报、源码匹配、裸依赖复制、整份快照刷新或降低行为断言消除失败。历史 Run 与已发布材料保持原始身份。

后续第一批已在上述共同边界收束：20 个定向合同、20 个错误 owner 合同和 13 个 TypeScript 项目由父级复跑通过；旧 admission 与缺字段投影真实编译拒绝已核对。完整结果与未验证范围见 follow-up-verification.md。Rust 与 Catalog 两组仍待后续批次，full missing 59 / stale 10 保持可见。

后续第二批已删除裸 rustc 的独立装配，真实 Host/Agents 正例、唯一 E0277 负例和普通库恢复检查由父级复跑通过。新 Cargo 子进程的 Catalog 共享锁与资源接线列入第三批同一闭环，不把直接执行通过冒称 formal fast 已通过；完整 Host 的旧 API fixture 缺口保留。

第三批正式窗口验收暴露第一批同一数据边界的遗漏消费者：`projectWindowFixture.ts` 将 `evidence-long.json` 解包成 `Record<string, any>`，继续访问 Project 的 ChangeSummaryProjection 所不存在的 `read.attempt`。Run `2026-10-15T08-47-54-469Z-cbb20dce` 的浏览器 trace 首个 pageError 是 `Cannot read properties of undefined (reading 'attempt')`，对应 init script 中 `second.read.attempt`；初始化中断导致 Projects 不出现。它与第一批删除重复 Project read 的变更直接相关，不能列为无关存量失败。修法归回同一组：保留正式 summary/detail 分离，在直接 fixture 消费边界恢复真实类型约束，并检查同源直接消费者；不得恢复旧 read 副本、删除窗口断言或增加等待掩盖问题。必要适配纳入第三批最终闭环，重新独立 CR 与验收。


遗漏消费者已在正式类型边界修复，旧 summary.read 唯一 TS2339 编译拒绝、实际 JSON 合同和 2 项目 × 2 Change 身份回读通过；父级正式窗口重跑 Run `2026-10-15T09-00-26-707Z-5e4240d1` 的 35 个原子 case 全部通过。原失败与取消 Run 保留；最终 fast 的独立冻结执行结果见下文。


附带材料缺口：最终 fast 的 `catalog` 第四步出现 1 个 Tilt 发布产物检查 skipped（`expectedSkipped: false`，`stage Tilt before this artifact check`）。相对本轮起点，测试和 Tilt owner 均未修改；本次仅记录所需 staged Catalog 在冻结材料缺失的事实，不修改条件、不冒称通过、不自动扩展材料准备修复。对应 64 个 Catalog 原子 case passed；聚合 Definition 仍为 skipped。


最终 fast 同时确认另一项本轮直接相关装配缺口：真实 Host build script 在首条 Cargo check 中复制 Tauri bundle.resources，冻结源码缺 `../.runtime/notices`，exit 101；原子 enum case failed。该失败归回 Rust 编译装配组，说明 warm 工作树验证未证明独立冻结环境；随后已补齐局部编译配置边界并完成定向与正式冻结环境验收；原资源失败仍不能与 Tilt skipped 混为一组或称为预期 E0277。


附带执行不一致：新 fast Run `2026-10-15T09-25-33-582Z-c7feb380` 中两个未修改的 storage-distribution 非法来源用例在 5000ms 超时；前一 Run 同字节用例为 4356ms/4956ms passed。本轮与对应 owner 无差异，根本原因尚未确认；并发编译结束后的单次隔离 Run `2026-10-15T09-46-05-490Z-3cf760e7` 中 40 个原子 case 全过，两例为 3323ms/3241ms；原 5000ms 门限未修改。执行不一致及原失败保留，不新增修复任务，也不宣布稳定性根因已消除。


后续第三批目标修复已经验收：正式窗口 35/35 passed，最终 fast 的 chat-activity 70/70 passed，Catalog 语义与范围定向检查通过。最终 fast 真实结果仍为 18 Definitions passed / 1 failed / 1 skipped；失败是上述两项未修改用例超时，跳过是 Tilt 材料缺失。full 保留 49 missing / 0 stale，完整 Host、原生与真实 Agent 等缺口继续保留，详见 follow-up-verification.md。
