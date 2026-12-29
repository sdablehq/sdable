use crate::{
    acceptance::{AcceptProgress, AcceptStep, AcceptStepState},
    action::{ActionExecution, ActionKey},
    authority::{ChangeRecord, Stage},
    change_runtime::ChangeRuntimeIntegrity,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DraftRuntimeActivity {
    Editable,
    RecoverablePreparation,
    StartupActive,
    RecoverableStartup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunningRuntimeActivity {
    Executing,
    Idle,
    Inconsistent,
    StartupActive,
    RecoverableStartup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningAttention {
    pub interaction_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunningNotice {
    Attention,
    Running,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReadyRuntimeActivity {
    AwaitingHuman,
    Integrating { command_id: String },
    Finalizing { command_id: String },
    Recoverable { command_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "stage",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ChangeRuntimeState {
    Draft {
        activity: DraftRuntimeActivity,
    },
    Running {
        activity: RunningRuntimeActivity,
        attention: Option<RunningAttention>,
        notices: Vec<RunningNotice>,
    },
    Ready {
        acceptance: ReadyRuntimeActivity,
    },
    Done,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeRuntimeBlocker {
    InconsistentRuntime,
    DraftPreparationRecoveryRequired,
    AcceptInProgress,
    AcceptRecoveryRequired,
    AttentionRequired,
    ExecutionInProgress,
    CleanupPending,
    WorkspaceRecoveryRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CapabilityDecision {
    Allowed,
    Satisfied,
    Busy { reason: ChangeRuntimeBlocker },
    Blocked { reason: ChangeRuntimeBlocker },
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRuntimeCapabilities {
    pub edit_draft: CapabilityDecision,
    pub edit_runtime_selection: CapabilityDecision,
    pub materialize_definition: CapabilityDecision,
    pub approve_and_run: CapabilityDecision,
    pub stop: CapabilityDecision,
    pub resume: CapabilityDecision,
    pub remove: CapabilityDecision,
    pub rework: CapabilityDecision,
    pub accept: CapabilityDecision,
    pub recover_accept: CapabilityDecision,
    pub complete_accept: CapabilityDecision,
    pub delete: CapabilityDecision,
    pub begin_implementation: CapabilityDecision,
    pub request_ready: CapabilityDecision,
    pub report_blocker: CapabilityDecision,
}

impl ChangeRuntimeCapabilities {
    fn blocked_by(reason: ChangeRuntimeBlocker) -> Self {
        let blocked = CapabilityDecision::Blocked { reason };
        Self {
            edit_draft: blocked,
            edit_runtime_selection: blocked,
            materialize_definition: blocked,
            approve_and_run: blocked,
            stop: blocked,
            resume: blocked,
            remove: blocked,
            rework: blocked,
            accept: blocked,
            recover_accept: blocked,
            complete_accept: blocked,
            delete: blocked,
            begin_implementation: blocked,
            request_ready: blocked,
            report_blocker: blocked,
        }
    }

    pub(crate) fn during_cleanup(
        kind: crate::authority::cleanup::CleanupKind,
        stop: CapabilityDecision,
    ) -> Self {
        let mut capabilities = Self::blocked_by(ChangeRuntimeBlocker::CleanupPending);
        capabilities.stop = stop;
        capabilities.delete = CapabilityDecision::NotApplicable;
        capabilities.remove = CapabilityDecision::NotApplicable;
        match kind {
            crate::authority::cleanup::CleanupKind::Delete => {
                capabilities.delete = CapabilityDecision::Allowed
            }
            crate::authority::cleanup::CleanupKind::Remove => {
                capabilities.remove = CapabilityDecision::Allowed
            }
        }
        capabilities
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AcceptRuntimeFacts {
    pub command_id: String,
    pub done: bool,
    pub failed: bool,
    pub effects_complete: bool,
    pub requires_recovery: bool,
}

impl From<&AcceptProgress> for AcceptRuntimeFacts {
    fn from(progress: &AcceptProgress) -> Self {
        Self::from_steps(
            progress.command_id.clone(),
            progress.done,
            progress.failed,
            &progress
                .steps
                .iter()
                .map(|s| (s.step, s.state))
                .collect::<Vec<_>>(),
        )
    }
}

pub fn accept_progress_requires_recovery(
    progress: &AcceptProgress,
    mut lookup: impl FnMut(
        &crate::authority::ReceiptId,
    )
        -> Result<Option<crate::authority::EffectReceipt>, crate::error::ErrorInput>,
) -> Result<bool, crate::error::ErrorInput> {
    use crate::authority::ReceiptState;
    if progress.done {
        return Ok(false);
    }
    let Some(reason) = progress
        .failure
        .as_ref()
        .filter(|reason| !reason.is_empty())
    else {
        return Ok(true);
    };
    if !progress.failed
        || progress.finalization_started_at_ms.is_some()
        || progress.steps.len() != AcceptStep::ALL.len()
    {
        return Ok(true);
    }
    for step in AcceptStep::ALL {
        let mut matches = progress.steps.iter().filter(|item| item.step == step);
        let Some(item) = matches.next() else {
            return Ok(true);
        };
        if matches.next().is_some() {
            return Ok(true);
        }
        if step == AcceptStep::ArchiveOpenSpec
            && item.state == AcceptStepState::Skipped
            && item.receipt_id.is_none()
            && item.result.is_some()
            && item.error.is_none()
            && item.diagnostic.is_none()
        {
            continue;
        }
        if item.state != AcceptStepState::Failed
            || item.result.is_some()
            || item.diagnostic.is_some()
            || item.error.as_ref() != Some(reason)
        {
            return Ok(true);
        }
        let Some(id) = item.receipt_id.as_ref() else {
            let unprepared = step == AcceptStep::CommitWorktree
                && progress.presented_basis.as_ref().is_some_and(|basis| {
                    basis.final_commit_message.is_some() && basis.integration.is_none()
                });
            if unprepared {
                continue;
            }
            return Ok(true);
        };
        let Some(receipt) = lookup(id)? else {
            return Ok(true);
        };
        let key = match step {
            AcceptStep::ArchiveOpenSpec => "archive-openspec",
            AcceptStep::CommitWorktree => "commit-worktree",
            AcceptStep::FastForwardDestination => "fast-forward-destination",
            AcceptStep::StopChangeSessions => "stop-change-sessions",
            AcceptStep::CleanupWorktree => "cleanup-worktree",
        };
        let expected = format!(
            "accept|{}|{}|{}|{}|{}",
            progress.project_id.as_str(),
            progress.change_id.as_str(),
            progress.revision,
            progress.command_id,
            key
        );
        let commit_description = step == AcceptStep::CommitWorktree
            && ["accept-prepared-commit:v1:", "accept-commit-effect:v1:", "accept-prepared-commit:v2:", "accept-commit-effect:v2:"]
                .iter()
                .any(|prefix| {
                    receipt
                        .description
                        .strip_prefix(prefix)
                        .and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok())
                        .and_then(|v| {
                            v.get("command")
                                .and_then(|v| v.as_str())
                                .map(|s| s == progress.command_id)
                        })
                        .unwrap_or(false)
                });
        let archive_description = step == AcceptStep::ArchiveOpenSpec
            && crate::acceptance::IsolatedArchiveReceipt::from_description(&receipt.description)
                .ok()
                .flatten()
                .is_some_and(|basis| {
                    basis.command == progress.command_id && basis.original.validate().is_ok()
                });
        if receipt.project_id != progress.project_id
            || receipt.lease.project_id != progress.project_id
            || receipt.change_id.as_ref() != Some(&progress.change_id)
            || receipt.state != ReceiptState::Failed
            || receipt.result.as_ref() != Some(reason)
            || (receipt.description != expected && !commit_description && !archive_description)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

impl AcceptRuntimeFacts {
    pub(crate) fn from_steps(
        command_id: String,
        done: bool,
        failed: bool,
        steps: &[(AcceptStep, AcceptStepState)],
    ) -> Self {
        let state = |step| {
            steps
                .iter()
                .find(|(key, _)| *key == step)
                .map(|(_, state)| *state)
        };
        let effects_complete = crate::acceptance::external_effects_complete_for(state);
        let requires_recovery = !done;
        Self {
            command_id,
            done,
            failed,
            effects_complete,
            requires_recovery,
        }
    }
}

pub fn current_implementation<'a>(
    change: &ChangeRecord,
    executions: &'a [ActionExecution],
) -> Option<&'a ActionExecution> {
    executions
        .iter()
        .filter(|execution| {
            execution.kind == ActionKey::ImplementChange
                && execution.project_id == change.project_id
                && execution.change_id.as_ref() == Some(&change.id)
                && execution.attempt_id == change.attempt_id
        })
        .max_by_key(|execution| (execution.started_at_ms, execution.id.as_str()))
}

pub(crate) fn derive_runtime_state(
    change: &ChangeRecord,
    integrity: &ChangeRuntimeIntegrity,
    active: bool,
    interaction_ids: Vec<String>,
    accept_progress: Option<&AcceptRuntimeFacts>,
    accept_effect_live: bool,
    startup: crate::action::startup::PlanActivity,
    has_frozen_definition: bool,
) -> ChangeRuntimeState {
    match change.stage {
        Stage::Draft => ChangeRuntimeState::Draft {
            activity: if startup == crate::action::startup::PlanActivity::Active {
                DraftRuntimeActivity::StartupActive
            } else if matches!(
                startup,
                crate::action::startup::PlanActivity::Interrupted
                    | crate::action::startup::PlanActivity::Decision
            ) {
                DraftRuntimeActivity::RecoverableStartup
            } else if has_frozen_definition
                || change.attempt_id.is_some()
                || change.workspace.state == crate::authority::WorkspaceState::Active
            {
                DraftRuntimeActivity::RecoverablePreparation
            } else {
                DraftRuntimeActivity::Editable
            },
        },
        Stage::Running => {
            let attention =
                (!interaction_ids.is_empty()).then_some(RunningAttention { interaction_ids });
            let activity = if !integrity.is_healthy() {
                RunningRuntimeActivity::Inconsistent
            } else if startup == crate::action::startup::PlanActivity::Active {
                RunningRuntimeActivity::StartupActive
            } else if matches!(
                startup,
                crate::action::startup::PlanActivity::Interrupted
                    | crate::action::startup::PlanActivity::Decision
            ) {
                RunningRuntimeActivity::RecoverableStartup
            } else if active {
                RunningRuntimeActivity::Executing
            } else {
                RunningRuntimeActivity::Idle
            };
            let mut notices = Vec::new();
            if integrity.is_healthy() {
                if matches!(activity, RunningRuntimeActivity::Executing) {
                    notices.push(RunningNotice::Running);
                }
                if attention.is_some() {
                    notices.push(RunningNotice::Attention);
                }
            }
            ChangeRuntimeState::Running {
                activity,
                attention,
                notices,
            }
        }
        Stage::Ready => {
            let acceptance = match accept_progress {
                Some(progress)
                    if !progress.done && progress.failed && !progress.requires_recovery =>
                {
                    ReadyRuntimeActivity::AwaitingHuman
                }
                Some(progress) if !progress.done && (progress.failed || !accept_effect_live) => {
                    ReadyRuntimeActivity::Recoverable {
                        command_id: progress.command_id.clone(),
                    }
                }
                Some(progress)
                    if !progress.done
                        && !progress.effects_complete
                        && progress.requires_recovery =>
                {
                    ReadyRuntimeActivity::Integrating {
                        command_id: progress.command_id.clone(),
                    }
                }
                Some(progress) if !progress.done => ReadyRuntimeActivity::Finalizing {
                    command_id: progress.command_id.clone(),
                },
                _ => ReadyRuntimeActivity::AwaitingHuman,
            };
            ChangeRuntimeState::Ready { acceptance }
        }
        Stage::Done => ChangeRuntimeState::Done,
        Stage::Cancelled => ChangeRuntimeState::Cancelled,
    }
}

pub(crate) fn derive_runtime_capabilities(
    state: &ChangeRuntimeState,
    integrity: &ChangeRuntimeIntegrity,
) -> ChangeRuntimeCapabilities {
    let allowed = CapabilityDecision::Allowed;
    let na = CapabilityDecision::NotApplicable;
    let blocked = CapabilityDecision::Blocked {
        reason: ChangeRuntimeBlocker::InconsistentRuntime,
    };
    if !integrity.is_healthy() {
        return ChangeRuntimeCapabilities {
            edit_draft: blocked,
            edit_runtime_selection: blocked,
            materialize_definition: blocked,
            approve_and_run: if matches!(
                state,
                ChangeRuntimeState::Draft {
                    activity: DraftRuntimeActivity::RecoverablePreparation
                }
            ) {
                allowed
            } else {
                blocked
            },
            stop: if matches!(state, ChangeRuntimeState::Running { .. }) {
                allowed
            } else {
                blocked
            },
            resume: blocked,
            remove: if matches!(state, ChangeRuntimeState::Cancelled) {
                allowed
            } else {
                na
            },
            rework: blocked,
            accept: blocked,
            recover_accept: blocked,
            complete_accept: blocked,
            delete: if matches!(
                state,
                ChangeRuntimeState::Done | ChangeRuntimeState::Cancelled
            ) {
                na
            } else {
                allowed
            },
            begin_implementation: blocked,
            request_ready: blocked,
            report_blocker: blocked,
        };
    }
    match state {
        ChangeRuntimeState::Draft { activity } => ChangeRuntimeCapabilities {
            edit_runtime_selection: if *activity == DraftRuntimeActivity::Editable {
                allowed
            } else {
                CapabilityDecision::Blocked {
                    reason: ChangeRuntimeBlocker::DraftPreparationRecoveryRequired,
                }
            },
            edit_draft: if *activity == DraftRuntimeActivity::Editable {
                allowed
            } else {
                CapabilityDecision::Blocked {
                    reason: ChangeRuntimeBlocker::DraftPreparationRecoveryRequired,
                }
            },
            materialize_definition: if *activity == DraftRuntimeActivity::Editable {
                allowed
            } else {
                CapabilityDecision::Blocked {
                    reason: ChangeRuntimeBlocker::DraftPreparationRecoveryRequired,
                }
            },
            approve_and_run: if *activity == DraftRuntimeActivity::StartupActive {
                CapabilityDecision::Busy {
                    reason: ChangeRuntimeBlocker::ExecutionInProgress,
                }
            } else {
                allowed
            },
            stop: na,
            resume: na,
            remove: na,
            rework: na,
            accept: na,
            recover_accept: na,
            complete_accept: na,
            delete: allowed,
            begin_implementation: na,
            request_ready: na,
            report_blocker: na,
        },
        ChangeRuntimeState::Running { activity, .. } => ChangeRuntimeCapabilities {
            edit_draft: na,
            edit_runtime_selection: match activity {
                RunningRuntimeActivity::Inconsistent => blocked,
                RunningRuntimeActivity::StartupActive
                | RunningRuntimeActivity::RecoverableStartup => CapabilityDecision::Busy {
                    reason: ChangeRuntimeBlocker::ExecutionInProgress,
                },
                RunningRuntimeActivity::Executing | RunningRuntimeActivity::Idle => allowed,
            },
            materialize_definition: na,
            approve_and_run: na,
            stop: match activity {
                RunningRuntimeActivity::Executing => allowed,
                RunningRuntimeActivity::Idle => CapabilityDecision::Satisfied,
                RunningRuntimeActivity::Inconsistent => blocked,
                RunningRuntimeActivity::StartupActive => CapabilityDecision::Busy {
                    reason: ChangeRuntimeBlocker::ExecutionInProgress,
                },
                RunningRuntimeActivity::RecoverableStartup => CapabilityDecision::Satisfied,
            },
            resume: if matches!(
                activity,
                RunningRuntimeActivity::Idle | RunningRuntimeActivity::RecoverableStartup
            ) {
                allowed
            } else {
                na
            },
            remove: na,
            rework: na,
            accept: na,
            recover_accept: na,
            complete_accept: na,
            delete: allowed,
            begin_implementation: allowed,
            request_ready: allowed,
            report_blocker: allowed,
        },
        ChangeRuntimeState::Ready { acceptance } => {
            let (rework, accept, recover_accept, complete_accept) = match acceptance {
                ReadyRuntimeActivity::AwaitingHuman => (allowed, allowed, na, na),
                ReadyRuntimeActivity::Integrating { .. } => {
                    let busy = CapabilityDecision::Busy {
                        reason: ChangeRuntimeBlocker::AcceptInProgress,
                    };
                    (busy, busy, busy, na)
                }
                ReadyRuntimeActivity::Recoverable { .. } => (allowed, allowed, allowed, allowed),
                ReadyRuntimeActivity::Finalizing { .. } => {
                    let busy = CapabilityDecision::Busy {
                        reason: ChangeRuntimeBlocker::AcceptInProgress,
                    };
                    (busy, busy, busy, allowed)
                }
            };
            ChangeRuntimeCapabilities {
                edit_draft: na,
                edit_runtime_selection: na,
                materialize_definition: na,
                approve_and_run: na,
                stop: na,
                resume: na,
                remove: na,
                rework,
                accept,
                recover_accept,
                complete_accept,
                delete: allowed,
                begin_implementation: na,
                request_ready: CapabilityDecision::Satisfied,
                report_blocker: na,
            }
        }
        ChangeRuntimeState::Done | ChangeRuntimeState::Cancelled => ChangeRuntimeCapabilities {
            edit_draft: na,
            edit_runtime_selection: na,
            materialize_definition: na,
            approve_and_run: na,
            stop: na,
            resume: na,
            remove: if matches!(state, ChangeRuntimeState::Cancelled) {
                allowed
            } else {
                na
            },
            rework: na,
            accept: na,
            recover_accept: na,
            complete_accept: CapabilityDecision::Satisfied,
            delete: na,
            begin_implementation: na,
            request_ready: na,
            report_blocker: na,
        },
    }
}

#[cfg(test)]
mod deletion_tests;

#[cfg(test)]
mod cleanup_capability_tests;
