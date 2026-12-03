# Design

## 同因问题清单

| 组 | 触发与证据 | 原因与共同处理 |
| --- | --- | --- |
| D1 | startup_execution 比较保存版本并丢弃 Registry 诊断 | 运行消费者越权解释安装材料；Registry 提供原始 typed readiness，调用方只消费 |
| D2 | PreviewRuntimePanel 断边回传完整配置 | 读 DTO 被作为通用写输入；配置意图与单关系命令分离 |
| D3 | Capture 登记及文件恢复依赖 Binding.captures；旧保留路径可让已无 Preview 能力的 Binding 带有历史容器 | 原件生命周期放在可替换投影；迁出独立登记并适配全部消费者，当前能力按冻结 Service 判断 |
| D4 | startup test 已捕获 Node 后再次读取选择 | 基础推导重复；共享解析接受本次 Node |

不扩张到无关 Provider、发布或既有验收缺证。当前 Binding 身份筛选已存在，继续复用；当前 Preview 能力同时取自该代冻结 Service 的 presentation，历史保留的 Preview 容器不构成当前能力。

## 目标领域边界与复用

| 边界 | 已有基础与本次收敛 |
| --- | --- |
| Project Service Catalog | 复用 RuntimeStore 图校验、修订与原子写入；配置、关系和选择有明确命令 |
| Attempt Runtime | 复用 Controller、Basis、运行代次与资源 owner；统一新运行准入 |
| Bundle Installation | 复用 Registry active/inactive/operation；保留材料错误原身份 |
| Capture | 独立身份与 Attempt 归属，复用原件及 hardlink marker 恢复 |
| Startup Test Run | 保留独立临时资源与结果，复用材料解析 |

聚合按不变量和一致性责任划界，参考 [DDD Reference](https://www.domainlanguage.com/wp-content/uploads/2016/05/DDD_Reference_2015-03.pdf)。不要求五套新存储或控制器，不新增锁框架、事件总线或第二状态源。Core 负责确定性规则，Host 编排技术执行，UI/Agent 提交意图并投影事实。

## 冻结接口

- Host 配置输入为 ServiceConfigurationInput { name, bundleId, configuration }，拒绝额外字段。创建为空依赖，更新原子保留已有关系。当前 Bundle 推导 presentation/timeout 和精确引用。
- connect/disconnect_project_service_dependency(projectId, serviceId, dependencyServiceId, expectedRevision) 返回更新后的只读 Service。Core 在同一写入边界校验节点、DAG、修订并失效相关资格；不读取 Node/Bundle 或专属配置。
- Agent 提供对应连接/断开意图工具；service_bundle_configuration 读取当前 Registry，不接受调用方选择精确版本。
- 保存时 Service envelope 的 Bundle 引用保留为只读校验记录；不再作为命令输入或新启动 authority。实际运行 Basis/RunSpec 保留冻结精确身份，不重算历史摘要。
- Registry status_for_execution 返回同源状态或原始 ErrorInput；Catalog 检测失败不覆盖已验证安装可用性。材料错误不能重新命名为需要升级/缺依赖。
- shared service_material 解析接收本次捕获 Node。活跃运行复用原基础；新运行或整组结算后的重启才解析当前材料。stop 不重新进行启动准入。
- Capture 列表复用现有 ProjectProjection 的独立登记投影：聊天按 Project/Change/Turn 读取历史，Preview 按当前 Attempt 派生。read/delete(projectId,attemptId,captureId) 使用记录自身归属；不要求当前 Binding 或 serviceId。创建仍要求当前精确控制权。

## Capture 与数据转换

RegisteredPreviewCapture 保存 projectId/changeId/attemptId/sourceServiceId、可选 sourceRuntimeRevision/sourceRuntimeBasisDigest/sourceBundle，以及原 PreviewCapture。正式 registry 按 Capture ID 索引。

旧 Capture 可能跨 Binding 覆盖和重启保留，旧数据没有拍摄时运行代次。v11→v12 只能确认所属 Project/Change/Attempt/Service；旧 sourceRuntimeRevision/sourceRuntimeBasisDigest/sourceBundle 必须保持未知，不从当前载体 Binding 推断。原 ID/filePath/digest/verificationBasis/时间原样保存。新创建从有效 target 与对应冻结 Basis 记录来源。

运行状态刷新只能替换自身投影，必须保留写入边界内最新的独立 Capture 登记；旧运行快照不得抹掉新登记或复活已删除登记。

PNG 不为模型调整搬家；目录仍是所属文件 owner 的物理事实，不授予当前运行能力。marker 恢复根据正式独立登记及所属目录，不只枚举当前 Binding。删除旧 preserve_captures 和为了原件保留假 Preview 的路径。原件不得参与启动资格、升级或当前目标选择。

Runtime 11 decoder 使用稳定来源模型；注册唯一 11→12 转换。Project layout 8→9 在同一事务提交 payload、逻辑版本和物理版本并回读，保留旧 layout 8 来源检查。失败无部分转换，重开从最近提交版本继续，二次打开不重复转换。新数据直接当前格式。最终已授权 Attempt 删除收束私有原件和独立登记，Evidence 原件继续由自身 owner 保留。

## 文件所有权与验证

A 拥有 Host 配置/material、Agent 设置工具、native 注册和全部前端适配。B 拥有 Registry typed status、启动预检和启动测试 captured Node。C 拥有 Core Catalog/Capture、迁移、Capture 文件/命令/历史消费者以及 lifecycle/controller 的登记小段。协调者拥有 Spec、coverage、Catalog、集成验证与合并。共享文件单一 owner。

达到 900 物理行的修改文件按命名职责拆分；不机械搬运。完整 Core/Host 和前端构建走 Catalog，定向测试验证各 owner。strict OpenSpec、Scenario coverage、迁移原子失败/重开、真实 Agent 生产工具路径分别记录。独立 CR 在实现后发起，修复后复审；合并前核对 init HEAD、祖先、全部 worktree、未提交与冲突。fixture、编译、CR 不代替原生 App 或正式生产迁移证明。
