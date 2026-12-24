use super::*;
#[derive(Clone, Copy)]
pub(super) struct Policy {
    pub(super) display: HistoryDisplay,
    pub(super) time_kind: HistoryTimeKind,
    pub(super) lane: HistoryLane,
    pub(super) zh: &'static str,
    pub(super) en: &'static str,
}

fn policy(
    display: HistoryDisplay,
    time_kind: HistoryTimeKind,
    lane: HistoryLane,
    zh: &'static str,
    en: &'static str,
) -> Policy {
    Policy {
        display,
        time_kind,
        lane,
        zh,
        en,
    }
}

pub(super) fn action_policy(key: ActionKey) -> Policy {
    use HistoryDisplay as D;
    use HistoryLane as L;
    use HistoryTimeKind as T;
    match key {
        ActionKey::DefineChange => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "定义变更",
            "Define Change",
        ),
        ActionKey::ImplementChange => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "实施变更",
            "Implement Change",
        ),
        ActionKey::VerifyCandidate => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "验证 Candidate",
            "Verify Candidate",
        ),
        ActionKey::ApproveAndRun => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "确认后的启动过程",
            "Approved start",
        ),
        ActionKey::ResumeChange => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "继续执行",
            "Resume Change",
        ),
        ActionKey::AcceptChange => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "Accept 执行过程",
            "Accept Change",
        ),
        ActionKey::AgentTurn => policy(
            D::Hidden,
            T::LongRunning,
            L::System,
            "Agent Turn 内部执行",
            "Agent Turn",
        ),
        ActionKey::PreviewCapture => policy(
            D::Detail,
            T::LongRunning,
            L::System,
            "捕获 Preview",
            "Capture Preview",
        ),
        ActionKey::StartPreview => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "启动 Preview",
            "Start Preview",
        ),
        ActionKey::StopPreview => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "停止 Preview",
            "Stop Preview",
        ),
        ActionKey::IntegratePreview => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "应用 Preview 修改",
            "Integrate Preview",
        ),
        ActionKey::AdmitEvidence => policy(
            D::Detail,
            T::Instant,
            L::System,
            "接纳证明的执行过程",
            "Admit Evidence",
        ),
        ActionKey::StopAll => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "停止执行与运行资源",
            "Stop All",
        ),
    }
}

pub(super) fn event_policy(data: &HistoryData) -> Policy {
    use HistoryData as E;
    use HistoryDisplay as D;
    use HistoryLane as L;
    use HistoryTimeKind as T;
    match data {
        E::ImportedNote { .. } => policy(
            D::Main,
            T::Instant,
            L::Neutral,
            "导入的历史记录",
            "Imported note",
        ),
        E::ImportedBaseline { .. } => policy(
            D::Main,
            T::Instant,
            L::Neutral,
            "导入历史基线",
            "Imported baseline",
        ),
        E::ChangeCreated { .. } => policy(
            D::Main,
            T::Instant,
            L::Neutral,
            "创建变更",
            "Change created",
        ),
        E::DraftUpdated { .. } => policy(
            D::Detail,
            T::Instant,
            L::Neutral,
            "更新草稿",
            "Draft updated",
        ),
        E::DefinitionConfirmed { .. } => policy(
            D::Main,
            T::Instant,
            L::Human,
            "确认 Definition",
            "Definition confirmed",
        ),
        E::DefinitionRevisionRecorded { pending } => policy(
            if pending.is_some() {
                D::Main
            } else {
                D::Detail
            },
            T::Instant,
            L::Neutral,
            "记录 Definition 修订",
            "Definition revision recorded",
        ),
        E::ChangeStageChanged { .. } => policy(
            D::Main,
            T::Instant,
            L::System,
            "变更阶段变化",
            "Change stage changed",
        ),
        E::ExecutionStateChanged { .. } => policy(
            D::Detail,
            T::Instant,
            L::System,
            "执行状态变化",
            "Execution state changed",
        ),
        E::AttemptAllocated { .. } => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "分配 Attempt",
            "Attempt allocated",
        ),
        E::AttemptBound { .. } => policy(
            D::Detail,
            T::LongRunning,
            L::System,
            "绑定 Attempt",
            "Attempt bound",
        ),
        E::AttemptFailed { .. } => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "Attempt 失败",
            "Attempt failed",
        ),
        E::AttemptRetired { .. } => policy(
            D::Main,
            T::Instant,
            L::System,
            "退役 Attempt",
            "Attempt retired",
        ),
        E::ActionStarted { key, .. } => action_policy(*key),
        E::ActionStepRecorded { action_key, .. } => policy(
            D::Detail,
            action_policy(*action_key).time_kind,
            L::System,
            "行动步骤",
            "Action step",
        ),
        E::ActionSettled { receipt } => action_policy(receipt.kind),
        E::ActionObservationPreserved { .. } => policy(
            D::Detail,
            T::Instant,
            L::System,
            "恢复前执行记录",
            "Execution observation before recovery",
        ),
        E::HumanAttentionRaised { .. } => policy(
            D::Main,
            T::Instant,
            L::System,
            "需要 Human 处理",
            "Human attention needed",
        ),
        E::HumanDecisionRecorded { .. } => policy(
            D::Main,
            T::Instant,
            L::Human,
            "Human 决定",
            "Human decision",
        ),
        E::ReviewSaved { .. } => {
            policy(D::Main, T::Instant, L::Human, "保存 Review", "Review saved")
        }
        E::EvidenceRecorded { .. } => policy(
            D::Main,
            T::Instant,
            L::Neutral,
            "记录证明",
            "Evidence recorded",
        ),
        E::EvidenceAdmitted { .. } => policy(
            D::Main,
            T::Instant,
            L::System,
            "接纳证明",
            "Evidence admitted",
        ),
        E::EvidenceReviewRecorded { .. } => policy(
            D::Main,
            T::Instant,
            L::System,
            "证明复核",
            "Evidence reviewed",
        ),
        E::CandidateSealed { .. } => policy(
            D::Main,
            T::Instant,
            L::System,
            "形成 Candidate",
            "Candidate sealed",
        ),
        E::ProofApplicabilityChanged { .. } => policy(
            D::Main,
            T::Instant,
            L::System,
            "证明适用性变化",
            "Proof applicability changed",
        ),
        E::GateResultRecorded { .. } => {
            policy(D::Main, T::Instant, L::System, "Gate 结果", "Gate result")
        }
        E::EffectPrepared { .. } => policy(
            D::Detail,
            T::LongRunning,
            L::System,
            "准备外部操作",
            "Effect prepared",
        ),
        E::EffectSettled { .. } => policy(
            D::Detail,
            T::LongRunning,
            L::System,
            "外部操作结果",
            "Effect settled",
        ),
        E::AcceptRequested { .. } => policy(
            D::Main,
            T::Instant,
            L::Human,
            "请求 Human Accept",
            "Accept requested",
        ),
        E::AcceptStepRecorded { .. } => policy(
            D::Detail,
            T::LongRunning,
            L::System,
            "Accept 步骤",
            "Accept step",
        ),
        E::AcceptSettled { .. } => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "Accept 结果",
            "Accept settled",
        ),
        E::CleanupRequested { .. } => policy(
            D::Main,
            T::Instant,
            L::Neutral,
            "请求清理",
            "Cleanup requested",
        ),
        E::CleanupStepRecorded { .. } => policy(
            D::Detail,
            T::LongRunning,
            L::System,
            "清理步骤",
            "Cleanup step",
        ),
        E::CleanupFailed { .. } => policy(
            D::Main,
            T::LongRunning,
            L::System,
            "清理失败",
            "Cleanup failed",
        ),
        E::ChangeDeleted { .. } => policy(
            D::Main,
            T::Instant,
            L::System,
            "变更已删除",
            "Change deleted",
        ),
    }
}

pub(super) fn localized(zh: impl Into<String>, en: impl Into<String>) -> HistoryLocalizedText {
    HistoryLocalizedText {
        zh_cn: zh.into(),
        en_us: en.into(),
    }
}

pub(super) fn outcome(data: &HistoryData) -> HistoryResult {
    use crate::{action::ActionStatus as A, authority::ReceiptState as R};
    match data {
        HistoryData::ActionSettled { receipt } => match receipt.status {
            A::Completed => HistoryResult::Succeeded,
            A::Failed => HistoryResult::Failed,
            A::Cancelled => HistoryResult::Cancelled,
            A::NeedsInput => HistoryResult::NeedsInput,
            A::Active => HistoryResult::None,
        },
        HistoryData::ActionObservationPreserved { .. } => HistoryResult::None,
        HistoryData::ActionStepRecorded {
            status: ActionStepStatus::Failed,
            ..
        }
        | HistoryData::AttemptFailed { .. }
        | HistoryData::CleanupFailed { .. } => HistoryResult::Failed,
        HistoryData::AcceptStepRecorded {
            state: crate::acceptance::AcceptStepState::Failed,
            ..
        } => HistoryResult::Failed,
        HistoryData::EffectSettled { state: R::Failed } => HistoryResult::Failed,
        HistoryData::EffectSettled { state: R::Settled } => HistoryResult::Succeeded,
        HistoryData::AcceptSettled { failed: true, .. } => HistoryResult::Failed,
        HistoryData::AcceptSettled { done: true, .. } => HistoryResult::Succeeded,
        HistoryData::GateResultRecorded { result } => match result.outcome {
            crate::candidate_gate::CandidateGateOutcome::Succeeded => HistoryResult::Succeeded,
            crate::candidate_gate::CandidateGateOutcome::Failed => HistoryResult::Failed,
            crate::candidate_gate::CandidateGateOutcome::Interrupted => HistoryResult::Cancelled,
        },
        HistoryData::EvidenceReviewRecorded { review }
            if review.failure.is_some()
                || review
                    .verdicts
                    .as_ref()
                    .is_some_and(|v| v.iter().any(|item| !item.approved)) =>
        {
            HistoryResult::Failed
        }
        _ => HistoryResult::None,
    }
}

pub(super) fn summaries(data: &HistoryData) -> Vec<HistoryLocalizedText> {
    match data {
        HistoryData::ImportedNote { text } => vec![localized(text, text)],
        HistoryData::ActionObservationPreserved { .. } => vec![localized(
            "保留原计划、结果、诊断与已知时间；本记录不表示本轮执行成功。",
            "Original plan, result, diagnostics and known times; this observation does not establish the current execution's success.",
        )],
        HistoryData::HumanAttentionRaised { blockers, .. } => blockers
            .iter()
            .flat_map(|b| {
                [
                    localized(&b.title, &b.title),
                    localized(&b.explanation, &b.explanation),
                    localized(&b.human_action, &b.human_action),
                ]
            })
            .collect(),
        HistoryData::HumanDecisionRecorded { resolution, .. } => {
            vec![localized(resolution, resolution)]
        }
        HistoryData::ReviewSaved { review, .. } if !review.comments.overall.is_empty() => {
            vec![localized(
                &review.comments.overall,
                &review.comments.overall,
            )]
        }
        HistoryData::GateResultRecorded { result } => result
            .reason
            .as_ref()
            .map(|reason| vec![localized(reason, reason)])
            .unwrap_or_default(),
        HistoryData::EvidenceReviewRecorded { review } => {
            let mut lines = review
                .failure
                .as_ref()
                .map(|reason| vec![localized(reason, reason)])
                .unwrap_or_default();
            if let Some(verdicts) = &review.verdicts {
                lines.extend(
                    verdicts
                        .iter()
                        .filter(|v| !v.approved)
                        .map(|v| localized(&v.reason, &v.reason)),
                );
            }
            lines
        }
        HistoryData::ActionStepRecorded {
            key,
            status: ActionStepStatus::Failed,
            ..
        } => vec![
            localized(format!("步骤失败：{key}"), format!("Step failed: {key}")),
            localized("原记录未保存失败原因", "Failure reason was not recorded"),
        ],
        HistoryData::AcceptStepRecorded {
            step,
            state: crate::acceptance::AcceptStepState::Failed,
            ..
        } => vec![
            localized(
                format!("Accept 步骤失败：{step:?}"),
                format!("Accept step failed: {step:?}"),
            ),
            localized("原记录未保存失败原因", "Failure reason was not recorded"),
        ],
        HistoryData::AttemptFailed { .. }
        | HistoryData::EffectSettled {
            state: crate::authority::ReceiptState::Failed,
        } => vec![localized(
            "原记录未保存失败原因",
            "Failure reason was not recorded",
        )],
        HistoryData::ActionSettled { receipt } if receipt.status == ActionStatus::Failed => {
            let mut lines = Vec::new();
            if let Some(step) = &receipt.failed_step {
                lines.push(localized(
                    format!("失败步骤：{step}"),
                    format!("Failed step: {step}"),
                ));
            }
            if let Some(code) = receipt.error_code {
                lines.push(localized(
                    format!("错误代码：{}", code.get()),
                    format!("Error code: {}", code.get()),
                ));
            }
            if lines.is_empty() {
                lines.push(localized(
                    "原记录未保存失败原因",
                    "Failure reason was not recorded",
                ));
            }
            lines
        }
        HistoryData::CleanupFailed {
            failure_digest: Some(_),
        } => vec![localized(
            "原记录仅保存失败摘要",
            "Only a failure digest was recorded",
        )],
        HistoryData::CleanupFailed {
            failure_digest: None,
        } => vec![localized(
            "原记录未保存失败原因",
            "Failure reason was not recorded",
        )],
        _ => Vec::new(),
    }
}
