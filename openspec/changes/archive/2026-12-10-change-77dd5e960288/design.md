## Decisions
1. 删除 ExecutionErrorObserver 的 reportFailure、报告函数依赖，以及 track 和 observe 中主动报告的调用。reconcile、实时进度事件、命令返回及 actionPresentation.receiveProgress 均按同一规则消费回执。页面状态更新和局部错误详情使用现有执行投影。
2. 应用统一通知入口沿用来源故障事件及当前诊断读取。对本次 Turn 使用 sdable-host-diagnostics-changed 和 get_startup_diagnostics。收到可通知的故障时按来源身份处理；重新打开页面时由当前诊断完成补读。实施前逐一核对当前经观察器消费的动作是否已有来源报告；若发现某个应通知的真实故障仅有回执，在其最早确定失败的业务模块复用既有报告通道。
3. 范围限于回执观察与全局通知的职责。errorId 有无均不改变观察器的行为。验证请求次数的位置在通知归并之前。

## Spec 与验证
同一条通知规则由一个 worker 完成。新增场景覆盖仅有回执这一独立输入，现有场景覆盖漏事件补读、重复送达、关闭及历史。实时、补读和不同到达顺序为测试输入。