## MODIFIED Requirements

### Requirement: Bundle 配置按修订冻结
Host SHALL 分配保存位置并对配置保存执行修订检查。运行 SHALL 固定配置内容及 Bundle 版本和摘要，配置和运行目录 SHALL 分离。普通配置编辑不得替换活动运行；Bundle 升级 SHALL 遵守 managed-component-delivery 的无占用准入，不能代为停止运行。

#### Scenario: 修改配置不改变正在执行的运行
- **WHEN** Service 被编辑而原运行尚未停止
- **THEN** 已创建运行 SHALL 继续引用原始冻结材料，下一次运行才可使用新材料
- **AND** 原运行未结占用 SHALL 禁止 Bundle 升级；用户完成原运行清理后才可独立执行升级与下一次启动

#### Scenario: 旧配置明确失效
- **WHEN** 输入旧技术字段配置或不支持的格式
- **THEN** SHALL 明确拒绝并要求重建，不自动迁移或保留旧执行入口

#### Scenario: 运行期间配置差异仅提示
- **WHEN** Preview 尚未停止且当前所选 Service 的有效配置、依赖或已安装 Bundle 与运行 Basis 不同
- **THEN** Host SHALL 投影配置差异，界面在 Play/Pause 旁显示可悬停和键盘聚焦的提示
- **AND** 系统 SHALL NOT 自动重启或因该差异阻止停止、删除及状态读取；无变化或已停止时不显示提示

#### Scenario: 确认停止后使用当前服务配置
- **WHEN** 原有效服务图的绑定全部确认 stopped，Human 再次启动 Preview
- **THEN** Core SHALL 从原已选目标解析当前 Service 配置及依赖，Host 在启动边界解析当前 Bundle，形成新的运行 Basis 修订
- **AND** Attempt、Workspace 和既有 Capture SHALL 保留，既有历史引用中的原 Bundle 身份不得改写；旧运行期间或清理未确认时不得替换 Basis
- **AND** 新运行 SHALL 只使用 Registry 的唯一活动 Bundle，不恢复已退役版本，升级本身不得自动启动 Preview
- **AND** 已冻结的目标选择及空 Basis SHALL 继续遵循既有规则，不因 Project 默认值变化而静默替换

#### Scenario: 合法 JSON 重排不改变配置身份
- **WHEN** 支持的数据导入或重写仅改变 service.json 的缩进或对象键顺序
- **THEN** start SHALL 按结构化配置判断一致性，stop/remove SHALL 不执行配置相等门禁
- **AND** 没有停止确认且配置实际不同时不得覆盖旧运行配置

#### Scenario: 清理失败保留重试材料
- **WHEN** Host 资源 owner 尚未确认整组资源停止，或停止操作失败
- **THEN** Host SHALL 保留原配置和失败事实，不发布停止成功回执
- **AND** 重试清理 SHALL 不因当前配置变化或原 Bundle 缺失而被拦截，成功后才允许新配置启动

#### Scenario: 停止观察与监督清理分离
- **WHEN** Service 已报告 stopped 但其监督 owner 尚未释放
- **THEN** Host SHALL 在重新冻结前复用原运行的停止流程完成释放，清理失败保留旧 Basis 并允许重试
- **AND** SHALL NOT 仅凭界面或 worker 的 stopped 观察宣称资源已清理

#### Scenario: 配置变化保留历史截图
- **WHEN** 停止后新配置移除依赖服务，或原服务不再提供 Preview
- **THEN** 已有 Capture 及其原有身份 SHALL 按 Attempt 独立登记并保留可读，不要求保留已移除服务的 Binding；移除服务不参与新图启动，亦不因缺少新 Basis 配置阻止历史读取或所属资源清理
- **AND** 历史 Preview SHALL 保持 stopped 且不提供旧 endpoint 或控制能力

#### Scenario: Bundle 操作结束释放使用锁
- **WHEN** Bundle 操作离开作用域，但仍有该操作文件描述符的副本
- **THEN** Host SHALL 显式释放本操作的使用锁，不让副本延长逻辑占用
- **AND** 其他仍活跃的共享使用者与未清理运行 SHALL 继续阻止独占安装或卸载

#### Scenario: 新版拒绝现有服务配置
- **WHEN** 整组清理与升级完成后，Human 或绑定 Agent 显式启动，而当前 Bundle 不接受现有配置
- **THEN** Host SHALL 在创建运行资源前拒绝并要求编辑或重建配置，保留原配置和历史事实
- **AND** SHALL NOT 加载退役版本、自动迁移旧配置、改写历史 Bundle 身份或伪造启动成功
