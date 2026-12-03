# project-lifecycle/registration Specification

## Purpose

定义本地来源如何在明确同意后获得稳定的项目登记身份，以及接入或打开失败后从何处恢复。登记事实与 Git、控制目录和数据准备的外部效果分别结算。

## Requirements

### Requirement: 本地登记不以应用账号或 Provider 认证为前提

Human SHALL 能直接管理本地 Project。Provider 的可用性只约束依赖该 Provider 的操作。

#### Scenario: 未配置任何 Provider

- **WHEN** Human 打开本地项目管理入口且未登录或配置 Provider
- **THEN** 系统 SHALL 允许选择本地来源，并读取已登记项目及可用的持久事实，无需 Sdable App 账号

### Requirement: 接入效果与登记提交

Human 明确同意管理后，Host SHALL 按现有接入顺序协调来源观察、必要 Git 和控制目录建立、项目数据准备及注册事实提交。ProjectRegistry SHALL 维护稳定身份、来源归属、唯一性与登记事实；外部效果的执行和恢复 SHALL 由接入流程及相应资源 owner 承担。注册提交前失败与注册成功后打开失败 SHALL 继续使用现有不同反馈边界。重试 SHALL 以同一来源的真实结果和既有身份继续，SHALL NOT 因内存 Registry 克隆被丢弃而宣称外部效果从未发生，也不得为模拟回滚删除用户源码、Git 历史或未知内容。

#### Scenario: 有效项目接入后重复请求返回同一登记

- **WHEN** Human 同意管理有效来源，必要注册前步骤与 Registry 提交成功，随后同一规范化来源（含等价路径）再次请求注册
- **THEN** 系统 SHALL 返回同一 Project 身份和已提交登记；首次接入及重试都保留既有源码、Git 历史和无关用户内容，随后沿既有打开流程验证可用性
- **AND** 重复请求 SHALL 不重复初始化已有 Git、控制目录或项目数据库

#### Scenario: 注册提交前失败保留效果并可重试

- **WHEN** 必要 Git 或管理结构已由受控流程建立，但后续项目数据准备或 Registry 提交失败
- **THEN** 系统 SHALL 在管理入口保留原失败，并以实际结果区分已完成步骤和未提交登记
- **AND** Human 重试 SHALL 校验相同来源与所有权后继续，不覆盖已有业务数据、不重复登记或删除用户内容

#### Scenario: 注册完成后打开失败保留身份

- **WHEN** Project 已完成注册，但后续 OpenSpec 准备或首屏必要读取失败
- **THEN** 系统 SHALL 保留已注册身份并沿既有项目打开反馈报告失败阶段和底层诊断
- **AND** 再次打开 SHALL 复用同一 Project，不能重新注册或将其宣告为已就绪

#### Scenario: 未同意或来源归属冲突拒绝接入

- **WHEN** Human 尚未同意首次管理该来源，或接入发现未知控制目录、来源身份冲突、未完成移除或不可验证的原有数据
- **THEN** 系统 SHALL 按原准入规则拒绝接入，并保留源文件、Git 历史与未知内容
- **AND** 接入重试 SHALL 不猜测所有权、默认接纳未知数据或自动完成无关移除

### Requirement: 登记的来源暂不可用

Registry SHALL 保留已登记 Project 的稳定身份、来源绑定和管理位置。

#### Scenario: 已注册文件夹无法打开

- **WHEN** 已登记的本地来源暂时不可用
- **THEN** 系统 SHALL 保留登记，报告可恢复的文件夹不可用结果，并允许从原身份进入恢复流程
