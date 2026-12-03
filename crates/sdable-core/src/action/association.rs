use super::{ActionActor, ActionExecution, ActionExecutionId, ActionKey, ActionStatus};
use crate::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    change_runtime::{CapabilityDecision, ChangeRuntime},
    session::SessionId,
};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ActionObject {
    Project {
        project_id: ProjectId,
    },
    Change {
        project_id: ProjectId,
        change_id: ChangeId,
    },
    Session {
        project_id: ProjectId,
        session_id: SessionId,
    },
    Attempt {
        project_id: ProjectId,
        change_id: ChangeId,
        attempt_id: AttemptId,
    },
    Unknown {
        project_id: ProjectId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ActionDecision {
    Known(CapabilityDecision),
    Unknown(UnknownDecision),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnknownDecision {
    status: &'static str,
    reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OriginalBasis {
    pub attempt_id: Option<AttemptId>,
    pub source_command_id: Option<String>,
    pub accept_command_id: Option<String>,
    pub material_basis: Option<String>,
    pub configuration_basis: Option<String>,
    pub confirmation_basis: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionApplicability {
    pub execution_id: ActionExecutionId,
    pub object: ActionObject,
    pub original_basis: OriginalBasis,
    pub current_decision: ActionDecision,
    pub continuation_decision: ActionDecision,
    pub responsibility: Responsibility,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Responsibility {
    pub status: &'static str,
    pub reason: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcceptOwnerObservation {
    Unavailable,
    Observed,
}

struct ChangeFacts<'a> {
    project_id: &'a ProjectId,
    change_id: &'a ChangeId,
    attempt_id: Option<&'a AttemptId>,
    revision: u64,
    state: &'a crate::change_runtime::ChangeRuntimeState,
    capabilities: &'a crate::change_runtime::ChangeRuntimeCapabilities,
    accept_execution: Option<&'a crate::acceptance::AcceptExecution>,
    accept_progress: Option<&'a crate::acceptance::AcceptProgress>,
    effect_receipts: &'a [crate::authority::EffectReceipt],
    gate_results: Option<&'a [crate::candidate_gate::CandidateGateResult]>,
    evidence: Option<&'a [crate::evidence::EvidenceRecord]>,
    attempt_bound: Option<bool>,
    has_sessions: Option<bool>,
}

fn responsibility(
    action: &ActionExecution,
    facts: &ChangeFacts,
    associated: bool,
) -> Responsibility {
    if associated && action.kind == ActionKey::AcceptChange {
        if facts.accept_execution.is_some_and(|execution| {
            action.source_command_id.as_deref() == Some(execution.command_id.as_str())
        }) {
            return Responsibility {
                status: "active",
                reason: "原验收执行仍由 Host 持有",
            };
        }
        if let Some(progress) = facts
            .accept_progress
            .filter(|progress| action.accept_command_id() == Some(progress.command_id.as_str()))
        {
            if progress
                .closing
                .as_ref()
                .is_some_and(|closing| !closing.remaining.is_empty())
                || progress
                    .steps
                    .iter()
                    .filter_map(|step| step.receipt_id.as_ref())
                    .any(|id| {
                        facts.effect_receipts.iter().any(|receipt| {
                            &receipt.id == id
                                && receipt.state == crate::authority::ReceiptState::Prepared
                        })
                    })
            {
                return Responsibility {
                    status: "unresolved",
                    reason: "原验收回执仍有未完成的关闭或效果责任",
                };
            }
        }
    }
    Responsibility {
        status: "unknown",
        reason: "未取得足以判断原执行与资源收尾的事实",
    }
}

fn unknown(reason: &'static str) -> ActionDecision {
    ActionDecision::Unknown(UnknownDecision {
        status: "unknown",
        reason,
    })
}

fn object(action: &ActionExecution) -> ActionObject {
    let project_id = action.project_id.clone();
    match action.kind {
        ActionKey::StopAll | ActionKey::IntegratePreview if action.change_id.is_none() => {
            ActionObject::Project { project_id }
        }
        ActionKey::StopAll | ActionKey::IntegratePreview => ActionObject::Unknown { project_id },
        ActionKey::AgentTurn => match (&action.actor, &action.session_id) {
            (ActionActor::Human | ActionActor::HostRecovery, Some(session_id)) => {
                ActionObject::Session {
                    project_id,
                    session_id: session_id.clone(),
                }
            }
            (ActionActor::Agent { session_id: source }, Some(target))
                if source != target.as_str() =>
            {
                ActionObject::Session {
                    project_id,
                    session_id: target.clone(),
                }
            }
            _ => ActionObject::Unknown { project_id },
        },
        ActionKey::PreviewCapture | ActionKey::StartPreview | ActionKey::StopPreview => {
            match (&action.change_id, &action.attempt_id) {
                (Some(change_id), Some(attempt_id)) => ActionObject::Attempt {
                    project_id,
                    change_id: change_id.clone(),
                    attempt_id: attempt_id.clone(),
                },
                (Some(change_id), None) if action.kind != ActionKey::PreviewCapture => {
                    ActionObject::Change {
                        project_id,
                        change_id: change_id.clone(),
                    }
                }
                _ => ActionObject::Unknown { project_id },
            }
        }
        ActionKey::DefineChange
        | ActionKey::ImplementChange
        | ActionKey::VerifyCandidate
        | ActionKey::ApproveAndRun
        | ActionKey::ResumeChange
        | ActionKey::AcceptChange
        | ActionKey::AdmitEvidence => match &action.change_id {
            Some(change_id) => ActionObject::Change {
                project_id,
                change_id: change_id.clone(),
            },
            None => ActionObject::Unknown { project_id },
        },
    }
}

fn missing_domain_facts(action: &ActionExecution) -> &'static str {
    match action.kind {
        ActionKey::StopAll => "项目停止需当前 Session、执行与资源 owner 的完整事实",
        ActionKey::IntegratePreview => "项目文件应用需原请求文件和当前写入条件",
        ActionKey::AgentTurn => "Session 发起 Turn 需目标、调用者、输入与运行环境",
        ActionKey::PreviewCapture => "截图需精确 Attempt、服务与当前 Preview 事实",
        ActionKey::StartPreview | ActionKey::StopPreview => {
            "Preview 控制需当前 Attempt 的服务和资源 owner 事实"
        }
        ActionKey::VerifyCandidate => "验证需当前材料、配置和验证请求依据",
        ActionKey::AdmitEvidence => "提交 Evidence 需当前 Attempt、材料与原证据依据",
        ActionKey::DefineChange => "Definition 资格需当前 Change 和确认依据",
        ActionKey::ImplementChange
        | ActionKey::ApproveAndRun
        | ActionKey::ResumeChange
        | ActionKey::AcceptChange => "当前 Change 及操作 owner 事实不可读取",
    }
}

fn no_continuation(action: &ActionExecution) -> bool {
    matches!(
        action.kind,
        ActionKey::DefineChange
            | ActionKey::VerifyCandidate
            | ActionKey::AgentTurn
            | ActionKey::PreviewCapture
            | ActionKey::StartPreview
            | ActionKey::StopPreview
            | ActionKey::IntegratePreview
            | ActionKey::AdmitEvidence
            | ActionKey::StopAll
    ) && action.status == ActionStatus::Completed
        && !matches!(object(action), ActionObject::Unknown { .. })
}

fn original_basis(action: &ActionExecution) -> OriginalBasis {
    OriginalBasis {
        attempt_id: action.attempt_id.clone(),
        source_command_id: action.source_command_id.clone(),
        accept_command_id: action.accept_command_id().map(str::to_owned),
        material_basis: action.material_basis.clone(),
        configuration_basis: action.configuration_basis.clone(),
        confirmation_basis: action.confirmation_basis.clone(),
    }
}

pub fn unreadable(action: &ActionExecution, reason: &'static str) -> ActionApplicability {
    let mut result = without_change(action);
    result.continuation_decision = unknown(reason);
    result.responsibility = Responsibility {
        status: "unknown",
        reason,
    };
    result
}

pub fn without_change(action: &ActionExecution) -> ActionApplicability {
    ActionApplicability {
        execution_id: action.id.clone(),
        object: object(action),
        original_basis: original_basis(action),
        current_decision: unknown(missing_domain_facts(action)),
        continuation_decision: if no_continuation(action) {
            ActionDecision::Known(CapabilityDecision::NotApplicable)
        } else {
            unknown("原请求依据或未结束责任不足以判断继续资格")
        },
        responsibility: Responsibility {
            status: "unknown",
            reason: "未取得足以判断原执行与资源收尾的事实",
        },
    }
}

pub fn for_project_stop(action: &ActionExecution, admitted: bool) -> ActionApplicability {
    let mut result = without_change(action);
    if matches!(result.object, ActionObject::Project { .. }) {
        if action
            .result_summary
            .as_ref()
            .and_then(|summary| summary.get("stopResult").unwrap_or(summary).get("pending"))
            .and_then(serde_json::Value::as_array)
            .is_some_and(|pending| {
                pending.iter().any(|item| {
                    item.get("target").and_then(serde_json::Value::as_str) == Some("agentSessions")
                })
            })
        {
            result.responsibility = Responsibility {
                status: "unknown",
                reason: "原项目停止只记录 Session 集合，未给出可核对的原 Turn 身份",
            };
        }
        result.current_decision = if admitted {
            ActionDecision::Known(CapabilityDecision::Allowed)
        } else {
            ActionDecision::Known(CapabilityDecision::Busy {
                reason: crate::change_runtime::ChangeRuntimeBlocker::ExecutionInProgress,
            })
        };
    }
    result
}

pub fn for_project_files(
    action: &ActionExecution,
    pending: bool,
    readable: bool,
) -> ActionApplicability {
    let mut result = without_change(action);
    if !matches!(result.object, ActionObject::Project { .. }) {
        return result;
    }
    if pending {
        result.responsibility = Responsibility {
            status: "unresolved",
            reason: "原项目文件提交仍有待结算效果",
        };
        result.continuation_decision = if readable {
            ActionDecision::Known(CapabilityDecision::Allowed)
        } else {
            unknown("原文件效果的当前检查失败，请重试读取")
        };
    } else if action.status == ActionStatus::Completed {
        result.continuation_decision = ActionDecision::Known(CapabilityDecision::NotApplicable);
        result.responsibility = Responsibility {
            status: "settled",
            reason: "原项目文件提交已完成且无待结算回执",
        };
    }
    result
}

pub fn gate_result_matches(
    action: &ActionExecution,
    gate: &crate::candidate_gate::CandidateGateResult,
) -> bool {
    gate.action_execution_id == action.id
        && gate.project_id == action.project_id
        && action.change_id.as_ref() == Some(&gate.change_id)
        && action.attempt_id.as_ref() == Some(&gate.attempt_id)
        && action.material_basis.as_deref() == Some(gate.material_basis.as_str())
        && action.configuration_basis.as_deref() == Some(gate.configuration_basis.as_str())
}

pub fn evidence_result_matches(
    action: &ActionExecution,
    record: &crate::evidence::EvidenceRecord,
) -> bool {
    record.source_action_execution.as_ref() == Some(&action.id)
        && record.project_id == action.project_id
        && action.change_id.as_ref() == Some(&record.change_id)
        && action.attempt_id.as_ref() == Some(&record.attempt_id)
}

pub fn with_committed_results(
    action: &ActionExecution,
    mut observation: ActionApplicability,
    gate_result: bool,
    evidence_result: bool,
) -> ActionApplicability {
    if observation.execution_id != action.id
        || matches!(observation.object, ActionObject::Unknown { .. })
    {
        return observation;
    }
    if action.kind == ActionKey::VerifyCandidate
        && matches!(
            action.status,
            ActionStatus::Completed | ActionStatus::Failed | ActionStatus::Cancelled
        )
        && gate_result
    {
        observation.responsibility = Responsibility {
            status: "settled",
            reason: "原验证结果已与其 Action 原子提交",
        };
    } else if action.kind == ActionKey::AdmitEvidence
        && action.status == ActionStatus::Completed
        && evidence_result
    {
        observation.responsibility = Responsibility {
            status: "settled",
            reason: "原 Evidence 与其 Action 已原子提交",
        };
    }
    observation
}

pub fn for_session(
    action: &ActionExecution,
    sessions: &crate::session::SessionStore,
) -> ActionApplicability {
    let mut observed = without_change(action);
    let pending_turn = sessions.turn_for_action_receipt(action.id.as_str());
    let recorded_id = action
        .result_summary
        .as_ref()
        .and_then(|summary| summary.get("turnId"))
        .and_then(serde_json::Value::as_str)
        .map(|id| crate::session::TurnId::from(id.to_owned()));
    if pending_turn
        .as_ref()
        .zip(recorded_id.as_ref())
        .is_some_and(|(turn, id)| &turn.id != id)
    {
        observed.object = ActionObject::Unknown {
            project_id: action.project_id.clone(),
        };
        observed.current_decision = unknown("原 Action 的 Turn 关联互相矛盾，请重读诊断");
        observed.continuation_decision = unknown("原 Action 的 Turn 关联互相矛盾，请重读诊断");
        return observed;
    }
    let turn = pending_turn.or_else(|| recorded_id.and_then(|id| sessions.turn(&id)));
    if matches!(action.actor, ActionActor::Human | ActionActor::HostRecovery)
        && action
            .session_id
            .as_ref()
            .is_some_and(|id| turn.as_ref().is_some_and(|turn| id != &turn.session_id))
    {
        observed.object = ActionObject::Unknown {
            project_id: action.project_id.clone(),
        };
        observed.current_decision = unknown("原 Action 的 Session 与回执 Turn 不一致，请重读诊断");
        observed.continuation_decision =
            unknown("原 Action 的 Session 与回执 Turn 不一致，请重读诊断");
        return observed;
    }
    if let Some(turn) = &turn {
        if let Some(session) = sessions
            .session(&turn.session_id)
            .filter(|s| s.project_id == action.project_id)
        {
            observed.object = ActionObject::Session {
                project_id: action.project_id.clone(),
                session_id: session.id,
            };
        }
    }
    let ActionObject::Session {
        project_id,
        session_id,
    } = &observed.object
    else {
        return observed;
    };
    let Some(session) = sessions
        .session(session_id)
        .filter(|session| &session.project_id == project_id)
    else {
        observed.current_decision = unknown("所属 Session 不可读取或已移除");
        return observed;
    };
    if session.is_legacy() || session.status == crate::session::SessionStatus::Archived {
        observed.current_decision = ActionDecision::Known(CapabilityDecision::NotApplicable);
    } else if sessions.active_turn_for_session(session_id).is_some() {
        observed.current_decision = ActionDecision::Known(CapabilityDecision::Busy {
            reason: crate::change_runtime::ChangeRuntimeBlocker::ExecutionInProgress,
        });
    } else {
        observed.current_decision = unknown("Session 发起新 Turn 还需检查调用者、输入及运行环境");
    }
    if let Some(turn) = turn.as_ref().filter(|turn| turn.session_id == *session_id) {
        if !turn.status.is_terminal() {
            observed.responsibility = Responsibility {
                status: "active",
                reason: "所属 Session 的原 Turn 仍在执行",
            };
        } else {
            observed.continuation_decision =
                ActionDecision::Known(CapabilityDecision::NotApplicable);
            if matches!(
                action.status,
                ActionStatus::Completed | ActionStatus::Failed | ActionStatus::Cancelled
            ) && matches!(
                turn.outcome,
                Some(
                    crate::session::AgentTurnOutcome::Completed
                        | crate::session::AgentTurnOutcome::Failed
                        | crate::session::AgentTurnOutcome::Interrupted
                )
            ) {
                observed.responsibility = Responsibility {
                    status: "settled",
                    reason: "原 Turn 及其 Action 结果已结算",
                };
            }
        }
    }
    observed
}

pub fn for_change(
    action: &ActionExecution,
    runtime: &ChangeRuntime,
    accept_owner: AcceptOwnerObservation,
) -> ActionApplicability {
    for_change_with_session_presence(
        action,
        runtime,
        accept_owner,
        Some(!runtime.sessions.is_empty()),
    )
}

pub fn for_change_with_session_presence(
    action: &ActionExecution,
    runtime: &ChangeRuntime,
    accept_owner: AcceptOwnerObservation,
    has_sessions: Option<bool>,
) -> ActionApplicability {
    let facts = ChangeFacts {
        project_id: &runtime.change.project_id,
        change_id: &runtime.change.id,
        attempt_id: runtime.change.attempt_id.as_ref(),
        revision: runtime.change.revision,
        state: &runtime.state,
        capabilities: &runtime.capabilities,
        accept_execution: runtime.accept_execution.as_ref(),
        accept_progress: runtime.accept_progress.as_ref(),
        effect_receipts: &runtime.effect_receipts,
        gate_results: Some(&runtime.candidate_gate_results),
        evidence: Some(&runtime.evidence),
        attempt_bound: runtime
            .attempt
            .as_ref()
            .map(|attempt| attempt.state == crate::authority::AttemptState::Bound)
            .or_else(|| runtime.change.attempt_id.is_none().then_some(false)),
        has_sessions,
    };
    for_facts(action, &facts, accept_owner)
}

#[allow(clippy::too_many_arguments)]
pub fn for_change_observation(
    action: &ActionExecution,
    projection: &crate::authority::ChangeListProjection,
    progress: Option<&crate::acceptance::AcceptProgress>,
    active: Option<&crate::acceptance::AcceptExecution>,
    receipts: &[crate::authority::EffectReceipt],
    accept_owner: AcceptOwnerObservation,
    attempt_bound: Option<bool>,
    has_sessions: Option<bool>,
) -> ActionApplicability {
    let facts = ChangeFacts {
        project_id: &projection.change.project_id,
        change_id: &projection.change.id,
        attempt_id: projection.change.attempt_id.as_ref(),
        revision: projection.change.revision,
        state: &projection.state,
        capabilities: &projection.capabilities,
        accept_execution: active,
        accept_progress: progress,
        effect_receipts: receipts,
        gate_results: None,
        evidence: None,
        attempt_bound,
        has_sessions,
    };
    for_facts(action, &facts, accept_owner)
}

fn for_facts(
    action: &ActionExecution,
    facts: &ChangeFacts,
    accept_owner: AcceptOwnerObservation,
) -> ActionApplicability {
    let associated = action.project_id == *facts.project_id
        && action.change_id.as_ref() == Some(&*facts.change_id);
    let current = if associated {
        match action.kind {
            ActionKey::DefineChange => {
                ActionDecision::Known(facts.capabilities.materialize_definition)
            }
            ActionKey::ImplementChange => {
                ActionDecision::Known(facts.capabilities.begin_implementation)
            }
            ActionKey::ApproveAndRun => ActionDecision::Known(facts.capabilities.approve_and_run),
            ActionKey::ResumeChange => ActionDecision::Known(facts.capabilities.resume),
            ActionKey::AcceptChange
                if matches!(facts.state, crate::change_runtime::ChangeRuntimeState::Done) =>
            {
                ActionDecision::Known(CapabilityDecision::NotApplicable)
            }
            ActionKey::AcceptChange
                if accept_owner == AcceptOwnerObservation::Observed
                    && facts.accept_execution.is_some() =>
            {
                ActionDecision::Known(CapabilityDecision::Busy {
                    reason: crate::change_runtime::ChangeRuntimeBlocker::AcceptInProgress,
                })
            }
            ActionKey::AcceptChange if accept_owner == AcceptOwnerObservation::Observed => {
                ActionDecision::Known(facts.capabilities.accept)
            }
            ActionKey::AcceptChange => unknown("尚未取得验收执行 owner 的当前观察"),
            ActionKey::PreviewCapture | ActionKey::StartPreview | ActionKey::StopPreview
                if action
                    .attempt_id
                    .as_ref()
                    .is_some_and(|id| facts.attempt_id != Some(id)) =>
            {
                ActionDecision::Known(CapabilityDecision::NotApplicable)
            }
            ActionKey::PreviewCapture | ActionKey::StartPreview | ActionKey::StopPreview
                if facts.attempt_id.is_none() =>
            {
                ActionDecision::Known(CapabilityDecision::NotApplicable)
            }
            ActionKey::VerifyCandidate | ActionKey::AdmitEvidence
                if !matches!(
                    facts.state,
                    crate::change_runtime::ChangeRuntimeState::Running { .. }
                ) =>
            {
                ActionDecision::Known(CapabilityDecision::NotApplicable)
            }
            ActionKey::VerifyCandidate
                if facts.attempt_bound == Some(false) || facts.has_sessions == Some(false) =>
            {
                ActionDecision::Known(CapabilityDecision::NotApplicable)
            }
            ActionKey::AdmitEvidence if facts.attempt_id.is_none() => {
                ActionDecision::Known(CapabilityDecision::NotApplicable)
            }
            ActionKey::VerifyCandidate
            | ActionKey::AgentTurn
            | ActionKey::PreviewCapture
            | ActionKey::StartPreview
            | ActionKey::StopPreview
            | ActionKey::IntegratePreview
            | ActionKey::AdmitEvidence
            | ActionKey::StopAll => unknown(missing_domain_facts(action)),
        }
    } else {
        unknown("操作与当前 Change 没有可证明的关联")
    };
    let continuation = if no_continuation(action) {
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    } else if !associated {
        unknown("操作与当前 Change 没有可证明的关联")
    } else if action.kind == ActionKey::AcceptChange
        && action.status != ActionStatus::Active
        && matches!(facts.state, crate::change_runtime::ChangeRuntimeState::Done)
        && accept_owner == AcceptOwnerObservation::Observed
        && facts.accept_execution.is_none()
        && facts.accept_progress.is_some_and(|progress| {
            progress.done && action.accept_command_id() == Some(progress.command_id.as_str())
        })
        && !facts
            .effect_receipts
            .iter()
            .any(|receipt| receipt.state == crate::authority::ReceiptState::Prepared)
    {
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    } else if action.kind == ActionKey::AcceptChange
        && action.status != ActionStatus::Active
        && accept_owner == AcceptOwnerObservation::Observed
        && facts.accept_execution.is_none()
        && action.accept_command_id().is_some()
        && facts.accept_progress.is_some_and(|progress| {
            action.accept_command_id() == Some(progress.command_id.as_str())
                && progress.revision == facts.revision
        })
    {
        ActionDecision::Known(facts.capabilities.recover_accept)
    } else if action.kind == ActionKey::VerifyCandidate
        && action.status != ActionStatus::Active
        && action.source_command_id.is_some()
    {
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    } else if matches!(
        action.kind,
        ActionKey::ApproveAndRun
            | ActionKey::ResumeChange
            | ActionKey::ImplementChange
            | ActionKey::VerifyCandidate
            | ActionKey::AdmitEvidence
            | ActionKey::PreviewCapture
            | ActionKey::StartPreview
            | ActionKey::StopPreview
    ) && action.status != ActionStatus::Active
        && action
            .attempt_id
            .as_ref()
            .is_some_and(|id| facts.attempt_id != Some(id))
    {
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    } else {
        unknown("原请求依据或未结束责任不足以判断继续资格")
    };
    let result = ActionApplicability {
        execution_id: action.id.clone(),
        object: object(action),
        original_basis: original_basis(action),
        current_decision: current,
        continuation_decision: continuation,
        responsibility: responsibility(action, facts, associated),
    };
    let gate_result = associated
        && facts
            .gate_results
            .unwrap_or_default()
            .iter()
            .any(|gate| gate_result_matches(action, gate));
    let evidence_result = associated
        && facts
            .evidence
            .unwrap_or_default()
            .iter()
            .any(|record| evidence_result_matches(action, record));
    with_committed_results(action, result, gate_result, evidence_result)
}
