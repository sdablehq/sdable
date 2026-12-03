## 1. Spec 与实施准备

- [x] 1.1 核对 Current、相关 active Change、现有执行/退出调用链及并发工作区
- [x] 1.2 建立两组 delta、成熟方案比较、责任设计、全量迁移清单与待实现覆盖映射
- [x] 1.3 完成本阶段 OpenSpec strict、Scenario 计划映射检查与 Current 双向 Coverage；本阶段文档以单独的聚焦 commit 收束

## 2. 共享执行基础与首个闭环

- [ ] 2.1 实施前重查 Git/active delta，明确各拟改动文件的复用和大小门禁；建立不依赖 Tauri/Core 业务的共享进程能力与唯一 Host 组装
- [ ] 2.2 实现单 owner 监督、执行句柄、stdin/双流消费、技术结果与调用方断开后的所有权
- [ ] 2.3 实现有界调度、独立控制路径、资源冲突准入；覆盖长期进程与有限任务并存
- [ ] 2.4 实现取消、真实 deadline、停止升级、身份校验、后代/管道回收与平台适配器合约
- [ ] 2.5 实现私有结果/协议/日志隔离、有界日志、游标、终态可靠收束与持久化后通知
- [ ] 2.6 删除 Gate 原执行路径并接入首个完整 Human/Agent 闭环；验证非零与启动失败映射、期限、日志、取消和崩溃恢复

## 3. 全量迁移

- [ ] 3.1 删除并替换 Git 观察、材料、写入、Workspace 与集成中的所有旧外部执行路径
- [ ] 3.2 删除并替换 Node/OpenSpec 探测、材料生成、校验和 archive 的独立启动/等待路径
- [ ] 3.3 删除并替换 Agent 发现、模型/auth probe、Keychain 与登录交接的旧进程路径，保留凭据及外部交接边界
- [ ] 3.4 迁移 ACP/MCP 长连接与 Connector 安装，保留 Provider 协议和 Turn 生命周期，不扩大 dsh/Pi 支持范围
- [ ] 3.5 迁移 Web Preview Host、容器生命周期合约、Service setup/start 与镜像任务
- [ ] 3.6 迁移 Web computer/capture 与 Chromium 所属清理，迁移 Tauri Provider、原生 computer/编译及工具链探测
- [ ] 3.7 迁移 Bundle 下载、系统打开与进程工具；删除旧 timeout/probe helper 及第一方 Provider spawn 旁路
- [ ] 3.8 逐调用族完成成功、失败、取消/超时和适用恢复验证，记录平台/第三方边界，检查全量入口与旧配置零残留

## 4. 统一应用退出

- [ ] 4.1 建立应用级薄退出协调器，接入正常退出事件、重复请求合并、全范围清单与准入冻结；保持主窗口关闭行为
- [ ] 4.2 复用共享 UI primitive 实现应用层关闭进度、剩余资源通知与明确强制确认，覆盖 Agent、Process、Service 及附属进程去重
- [ ] 4.3 实现返回应用不重跑已停止工作、自然完成状态更新、首轮活动工作确认、空闲自动关闭及前端不可用时 Host 保留决定权
- [ ] 4.4 复用领域停止围栏、Turn 取消/结算与 transport 释放，协调已接纳工作、Goal 续跑及项目 Stop All 竞态
- [ ] 4.5 实现正常宽限与待关闭通知、显式强制回收、必要保存门禁、真实失败保留应用、重试与返回应用；不恢复已停止工作
- [ ] 4.6 验证退出/取消/完成/新任务竞态、跨项目及非 Change Session、协议超时、保存失败和 Host 崩溃恢复

## 5. 全量验收与治理收口

- [ ] 5.1 为每个 delta Scenario 接入真实测试并审查双向映射，保留现有 Core/Session/Preview 生命周期测试
- [ ] 5.2 验证响应性、资源限额、无换行洪峰、日志秘密、子进程逃逸、PID 复用和无限 EOF 风险
- [ ] 5.3 完成真实 Codex Agent 工具/Turn 与原生应用退出验证，记录其他 Provider/平台未验证项，不冒充通过
- [ ] 5.4 运行受影响 Core/Host/前端测试、构建、OpenSpec strict、Scenario coverage、源码大小及旧入口零残留门禁
- [ ] 5.5 复核迁移清单全部完成；审查 staged diff，只提交本次改动，不吞并并发修改
- [ ] 5.6 在能力实际成立并满足治理条件后推广完整 Current Requirements，更新真实 Coverage 与 basis，清理/归档 delta；不将工程 commit 等同 Human Accept 或发布


## 存储准备衔接的 Proposed 工作

- [ ] 将退出协调接到最小 Host 初始化；准备期间正常退出停在持久安全边界，失败可重试。
- [ ] 按实际 Host 所有权收集退出/安装范围；未打开/离线项目不单因未激活阻塞，已知未收束资源仍阻塞。
- [ ] 依 [统一 coverage](../consolidate-storage-and-unify-upgrades/coverage.md)验证准备退出与未激活项目场景；保留未注册 Preview 的既有覆盖。

## 2026-09-27 Project 准备失败后的退出修复

- [x] 只读复现 release App 的 Cmd+Q 无反馈，采样排除已观察时段的主线程锁等待，核对全局 ACP 误归因与未保存初始退出失败。
- [x] 先补 E21–E23 delta 与 coverage，明确现有退出协调器和 ACP owner 的责任。
- [x] 修正未打开 Project 的实际所有权判定；统一退出快照与失败原因，覆盖业务初始化前的等待和超时。
- [x] 运行 Host、浏览器、OpenSpec strict、Scenario coverage 和源码职责门禁，记录原生与真实 Provider 证明边界。
- [x] 审查 staged diff 并以独立 commit 收束；不将源码修复宣称为运行中的安装版已更新。

## 2026-09-30 方案重审后实施

先前已产生正常关闭的代码草稿和局部验证；由于关联的错误、超时、lease/Drop 入口尚未全部收敛，不能把“接通新 close 入口”标记为能力完成。已先按用户要求明确方案，用户随后明确要求按照方案实施，以下批次已按实际源码与定向验证更新；原生/真实 Agent 验收与提交仍明确保留。

- [x] 汇总同一关闭根因的入口，写出 owner、结果语义、先通知后等待、关联清理策略及有限批次方案。
- [x] 补齐 application-exit delta，并将 managed-process-execution 的退出期间升级权限指向同一约束。
- [x] 完成本轮 Spec strict、42 个退出 Scenario 的逐项映射、链接、Current coverage 与文档差异核对；结果见 validation.md，不代表实现通过。
- [x] 用户明确要求按照方案实施；恢复前完成各 owner 全调用链核对，明确共享接口及文件所有权。
- [x] A：收敛 finite/probe、ACP、Browser/Native 的正常/强制、错误、deadline、lease/Drop 与登记边界，验证成功/拒停/失败/重试。
- [x] B：适配 Session/Project、Preview/Bundle/Tilt 和准备，验证依赖顺序、busy、整组回收与必要保存。
- [x] C：适配 Host/UI，验证独立 owner 通知、返回后迟到结果、继续关闭、强制确认、快照恢复和更新授权。
- [x] D 的工程部分：运行受影响实现、Spec/coverage、IPC、writer、职责、release impact 与旧路径检查；通过与保留失败均按实际记录。
- [ ] D 的独立验收：原生 Cmd+Q/菜单/Dock、真实 Agent、准备与保存中断完整矩阵分别留证；7 项环境依赖用例未执行。
- [ ] 按用户已有决定保留无关 IPC、writer 和更新夹具问题；在阻塞被明确处理后再审查 staged diff，以边界清晰的 commit 收束。
- [ ] 能力成立后才推广 Current；工程 commit 不等于 Human Accept、安装或发布。

## 2026-10-01 Cursor Provider 正常关闭

- [x] 核对现场、仅握手真实 Cursor 对照、Current/active delta 与现有 ProviderLocalHooks/Child owner。
- [x] 先补 E43–E46，明确 Cursor 特有通知和退出结果归属、其他 Provider 隔离及失败恢复。
- [x] 在 Cursor Provider 实现正常终止通知与预期结果，原 owner 统一执行、等待和回收。
- [x] 运行受影响 Host/Provider 测试、真实 Cursor 空闲关闭、OpenSpec strict、Scenario coverage 与文件职责检查。
- [x] 审查 staged diff 并以独立 commit 收束；保持原生与活动工具验证边界。

## 2026-10-25 生命周期协调接口方案

本节先记录方案，用户随后明确授权本轮实施、验证和提交，并允许不做端到端验证。工程证据与保留失败见 [owner-lifecycle-verification.md](owner-lifecycle-verification.md)；独立 CR、主 Agent 验收和 commit 收束分别记录。

- [x] 核对当前 init、已有 owner/监督/进度调用链及 Current/active delta，形成有边界问题清单、成熟模式比较和复用决定。
- [x] 形成 owner-lifecycle-plan.md，补充 E47–E49 delta 与逐项覆盖计划，明确两阶段接口、混合报告、观察期限、文件责任与有限批次。
- [x] 完成本轮 OpenSpec strict、完整 delta Scenario 计划映射、Current coverage、本地链接和文档 diff 检查，实际结果及证明边界记录在 validation.md。
- [x] A：提炼共同报告和 ShutdownBatch 观察边界，删除原公共语义的重复解释并验证真实消费者。
- [x] B：接入 finite/process、ACP 与只读目录发现首个纵向闭环，覆盖生产 owner 及真实 OpenCode 只读发现关闭；原 ACP 两项基线失败保留。
- [x] C：适配 Session/Project、Preview、准备、退出和更新，核对共享 owner 的非 App 关闭调用方；原 request/round/instance/generation/lease 隔离统一验证。
- [x] D 的工程验证：首轮冻结源码定向回归 173 passed / 2 known baseline failed / 1 ignored；Spec/coverage、旧运行路径、owned rustfmt/diff 和职责体积检查已记录。原生 App 和真实 Agent Turn E2E 经用户允许未执行。
- [x] D 的独立验收：原独立 reviewer 已关闭 R1/R2，无新增可行动 P0/P1/P2；主 Agent 只读复核并独立执行 3 项关键回归，3 passed / 0 failed，按声明范围工程验收通过；保留基线失败与 E2E 豁免。
- [x] 提交收束：已审查仅本次 owned 文件的 staged diff，由本条所在 commit 收束；实际身份以 Git 历史为准，工程 commit 不代表 Human Accept。
- [ ] 实际能力成立且满足治理条件后再处理 Current 推广；本轮方案提交不代表 Human Accept 或发布。
